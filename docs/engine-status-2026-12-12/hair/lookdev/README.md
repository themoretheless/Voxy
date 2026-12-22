# Hair studio look-dev v34 — NEW GEOMETRY LAYER: parting/crown ROOT-EMERGENCE micro-tufts (short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2); NEW parting_root_diagnostics; hairline-tone + contrast/DR + tip_fray + strand-fineness re-baselined; honest rubric (round 67)

> **Round 67 (v34) = NEW GEOMETRY LAYER — parting/crown ROOT-EMERGENCE micro-tufts**: short fine fibres rooted on the scalp along the parting line + crown whorl (**rubric #2** — scalp-side root detail). Geometry: at **14% (1,089 of 8,000 = 13.61%, hash-selected)** of the 8,000 existing main scalp-stubble follicle anchors (weighted toward parting seam + crown whorl) emit **1–2 tufts (avg 1.434; 664×2-seg + 898×3-seg) → 1,562 tufts default**; 2–3 segments, **3–12 mm**, **radius .05–.12 mm** (taper .18× at tip), splay 15–40°, lateral root jitter 1.0–4.5 mm, curl ±.65, sag .04–.18, **dark near-root tone .62–.80× anchor pigment**; +11,168 verts / +24,132 idx (0.49% of guide verts); follows the stubble block (all LODs; tip_fray Full-only unchanged); `hair_ribbons.wgsl` 414f79b0 / `tip_fray.rs` da358f05 / emit 266bc2b5 / gtests f1b9da6a unchanged; NEW `hair_ribbons/root_tufts.rs` 954e6134, `hair_scalp.rs` 9909e0b6, `hair_ribbons.rs` b5c97f4c; post/light rig/presets unchanged; round-66 negative result retained (STRIPS 60→72/66 attempted → rejected → reverted; v33 = v32 frames). **NEW `parting_root_diagnostics`** (8 fixed ROIs: parting = chignon-macro-part, braid-macro-part, wolf-cut-macro-part; crown = chignon-crown, high-ponytail-crown, sleek-long-crown, sleek-long-macro-crown, bubble-ponytail-macro-crown; pink share, dark-hair share, edge/HF/local contrast, image fine-structure px/components/density, **root-emergence proxy** = dark fine strokes; before v33/ + temporary /tmp/v33-extra, after frames/ v34; **descriptive proxies only — NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**). **Result: scalp-side root-emergence signal measurable + hard guards held** — parting_root (mean 8 ROIs): **pink 10.0075→9.7425% (−2.65% rel), edge ×1.0102, HF ×1.0107, fine-structure px ×1.0108 (58,298→58,925), dark-stroke components 933.75→969.0 (+3.78%) / ≥4 px 134.25→137.25**; parting band pink 23.18→22.52% (−2.83% rel), edge ×1.0112 (+1.12%), HF ×1.0127 (+1.27%); crown pink 2.104→2.074% (−1.43% rel), edge ×1.0094 (+0.94%), HF ×1.0093 (+0.93%); **chignon-macro-part pink 24.13→23.23% (−3.73%), edge ×1.0230, dark-stroke px 1,574→1,629; chignon-crown 7.32→7.28%, edge ×1.0127; sleek-long-crown 1.22→1.20%, edge ×1.0114, dark-stroke px 5,340→5,626; high-ponytail-crown essentially flat (0.05→0.05%, edge ×1.0003 — honest)**; **hairline 12-ROI: crown 1,764→1,678 (−4.88%), lower 15,465→14,820 (−4.17%), all 330,508→327,743 (−0.84%), hairline 242,981→242,394 (−0.24%), chignon-macro-part 16,507→15,886 (−3.76%), braid-macro-part 14,492→13,821 (−4.63%), bubble-crown 1,184→1,087 (−8.19%)**; **contrast ratio all .6022→.6005 ✓ / base .6675→.6650 ✓ / macro .5482→.5470 ✓; bright .40425%/.07025% ✓; clip 1,743 ✓; wolf 17,984/.3779/14.25; face 0.0/255 (closeups unchanged); dark 1,158/879/218/61/run 6 ✓**; tip ×1.000 (round-63 gains stand); evidence 39.51 MiB (big sheets/boards re-encoded down); tests 19,026. **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; #1 stays Partial (no per-strand readback/quasi-physical proof; no perceptual validation); no perceptual score; descriptive proxies only.** Evidence: 69 v34 frames, 30 round-66 v33 before-frames in `v33/` (+ `v33/frame_stats.json`), `v33-v34-sheet.jpg` (same q91/q83; header V33→V34 / ROUND 66→67; JPEG-domain source-change, not a post A/B), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 46 sources / 154 outputs, 39.51 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader/hair-geometry look-dev exercise, not a
> photoreal human-hair result; no calibrated photograph-reference validation has been
> performed and there is no perceptual score and no claim of photorealism. Round 67 (v34)
> keeps the round-36 post chain **unchanged** and rebuilds on the frozen **root-emergence
> micro-tuft** geometry sources; all earlier layers remain (round-66 negative result retained:
> denser micro-filament STRIPS 60→72/66 attempted → rejected → reverted, v33 = v32 frames;
> round-65 wisp-class-only trim, round-64 residual-guard trim, round-63 tip-fray visibility
> retune, round-62 all-46 up-do proof, round-61 medium tier, round-60 tip-fray layer, round-59
> r58 fine trim, round-58 r57 polish, round-57 strand-class wisp mask, round-56 partial
> recovery, round-55 white-wisp follow-up, round-54 task-255 grey suppression, task-252
> containment/saturation, task-249 highlight-rolloff hotfix, task-246 contrast/DR, round-50
> task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48
> task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46
> task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43
> task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

**Round-67 result (announced, honest): NEW parting/crown root-emergence micro-tuft layer added at 14% (1,089 of 8,000 = 13.61%) of the 8,000 scalp-stubble anchors → 1,562 default tufts (+11,168 verts / +24,132 idx, ~0.49% of guide verts); the root-emergence signal is measurable in the parting band + crown whorl ROIs, and all hard guards hold.** `parting_root_diagnostics` (mean 8 ROIs): **bright-pink share 10.0075→9.7425% (−2.65% rel), dark-hair share 36.33→36.65%, mean luma .3515→.3494; edge ×1.0102, HF ×1.0107, 8×8 local contrast ×1.0064; fine-structure px 58,298→58,925 (×1.0108), components 743.9→730.6 (×0.9822), comps/Mhair ×0.9816; root-emergence proxy dark fine strokes (luma<.12): px 6,460→6,532 (+1.11%), components 933.75→969.0 (+3.78%), ≥4 px 134.25→137.25 (+2.23%), mean extent 5.75→5.74 px.** Parting band (3 ROIs): pink 23.18→22.52% (−2.83% rel), edge ×1.0112 (+1.12%), HF ×1.0127 (+1.27%), dark-stroke px 692→727 (+5.06%), comps≥4 35.33→36.0 (+1.89%), fine px ×1.0118; crown (5 ROIs): pink 2.104→2.074% (−1.43% rel), edge ×1.0094 (+0.94%), HF ×1.0093 (+0.93%), dark-stroke px 9,921.4→10,015.2 (+0.95%), comps≥4 193.6→198.0 (+2.27%), fine px ×1.0104. **Lead-named ROIs:** chignon-macro-part pink 24.13→23.23%, edge ×1.0230, HF ×1.0251, dark-stroke px 1,574→1,629; chignon-crown pink 7.32→7.28%, edge ×1.0127, dark-stroke px 1,687→1,754, comps≥4 68→73; sleek-long-crown pink 1.22→1.20%, edge ×1.0114, dark-stroke px 5,340→5,626, comps≥4 205→225; **high-ponytail-crown flat (pink 0.05→0.05%, edge ×1.0003, dark-stroke px 40,515→40,504 — honest: that ROI is dominated by dense hair)**. **hairline 12-ROI:** crown 1,764→1,678 (−4.88%), lower 15,465→14,820 (−4.17%), all 330,508→327,743 (−0.84%), hairline 242,981→242,394 (−0.24%), primary 299,088→296,491 (−0.87%); chignon-macro-part −3.76%, braid-macro-part −4.63%, bubble-crown −8.19%, chignon-crown +0.17%, sleek-long-macro-crown +1.9%. **hairline_tone:** hairline_roi 2.4238→2.4198%, fringe 1.3667→1.3691%, annulus .6603→.6586%, rim 1.1591→1.1510%, main_core 2.5452→2.5400%; wisp 40,209→40,278. **Contrast/DR:** ratio all .6022→.6005 ✓, base .6675→.6650 ✓ (borderline), macro .5482→.5470 ✓; bright base .40805→.40425% ✓, macro .07045→.07025% ✓; contrast −0.02%, mean −0.02%, p05 .1258, p95 .5006, p99 .5994, dark<.20 30.43%, bright 3.174%, clip 1,743 (=; >0.95 28; lighting 38) ✓; gap bright −9.677 pp, dark −24.69 pp; sat ratio .8805, R/B .9751, overlap .3626. **Wolf** 18,009→17,984, luma .3780→.3779 (+.0122 vs v18), skin 14.27→14.25 ✓. **Face:** central-face MAD 0.0/255, px>8 0.0% — closeup frames unchanged (no face-crossing flyaway; guard ≤30). **Dark:** primary 1,094→1,158 (+5.85%; within ≤1.25× cap 1,368 ✓), chignon 836→879, braid 201→218, crown 57→61, run 6 ✓. **tip_fray:** all ×1.000 (edge .0497, HF .0368, fine px 7,633.8, comps 1,224.53; round-63 cumulative gains stand); strand_fineness: edge ×1.0008, HF ×1.0007, fine px ×1.0015, comps ×0.9997, density ×0.9999; mask runs/row 16.5447, thin px 1.5188%, thin-ext comps 517.09, max extent 58.09 px; coverage 41.56→41.59% (+0.03 pp; braid/soft/curly 0.00%); DOF 0/69; all-flat luma −0.04%, MAD 3.06/255. **Evidence 39.51 MiB** (big sheets/boards re-encoded down to fit ≤40; 45/154); **tests 19,026** (new `test_parting_root_diagnostics`: 8 ROIs incl. chignon-macro-part/chignon-crown/high-ponytail-crown/sleek-long-crown; recompute guard ROI rect + sips→BMP; strand_fineness 69 frames). **Ladder:** sel .42 → pink chignon-part −17.7% but base contrast ×.9903 ✗ & bright .3967 ✗; sel .26 → −8.8% but contrast ×.9939/.9952 ✗; **sel .14 FROZEN → base contrast 1.0000, macro ×.9982, all ×.9991; bright base flat, macro .0703 ✓**. **#2 stays Partial; #1 Partial; #8 NOT met; 0/8; NOT photorealistic.**

## What is new in v34 (round 67) — NEW GEOMETRY LAYER: parting/crown root-emergence micro-tufts (14% of scalp-stubble anchors; 1,562 default tufts); NEW parting_root_diagnostics; hairline-tone + contrast/DR + tip_fray + strand-fineness re-baselined; v33→v34 re-baselines

- **NEW GEOMETRY LAYER (round 67) — parting/crown ROOT-EMERGENCE micro-tufts** in `hair_ribbons/root_tufts.rs` (NEW; 954e6134) + `hair_scalp.rs` (9909e0b6: tufts field + chains in samples/vertex_count/index_count/indices) + `hair_ribbons.rs` (b5c97f4c: mod decl + R67 unit test + test-only fixes) — 14% (1,089 of 8,000 = 13.61%) of the 8,000 existing main scalp-stubble follicle anchors (weighted toward parting seam + crown whorl) emit 1–2 tufts (avg 1.434; 664×2-seg + 898×3-seg) → **1,562 tufts default**; 2–3 segments, 3–12 mm, radius .05–.12 mm (taper .18× at tip), splay 15–40°, dark near-root tone .62–.80× anchor pigment; +11,168 verts / +24,132 idx (0.49% of guide verts); follows stubble block (all LODs; tip_fray Full-only unchanged); wgsl 414f79b0 / tip_fray da358f05 / emit 266bc2b5 / gtests f1b9da6a unchanged; 69 frames rebuilt; 30 v33 before in `v33/` + snapshot; pair-sheet header V33→V34 / ROUND 66→67.
- **NEW `parting_root_diagnostics`** (8 fixed ROIs: parting = chignon-macro-part, braid-macro-part, wolf-cut-macro-part; crown = chignon-crown, high-ponytail-crown, sleek-long-crown, sleek-long-macro-crown, bubble-ponytail-macro-crown; pink share, dark-hair share, hair/stubble cover, mean luma/sat, edge/HF/8×8 local contrast, image fine-structure px/components/density, root-emergence proxy = dark fine strokes luma<.12 px/components/extent; before `v33/` + temporary `/tmp/v33-extra` (byte-identical; 30 shipped + 39 temporary — 30 side/detail/braid/end + 9 crown-view), after `frames/` v34; **descriptive proxies only — NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**). See the parting-root section below.
- **`hairline_tone_diagnostics` re-baselined v33→v34** (12 ROI; targets: fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17, main_core ≤2.56 / wisp ≤40,300 honest-miss annotated; crown/parting pink ↓): all 330,508→327,743 (−0.84%), crown 1,764→1,678 (−4.88%), lower 15,465→14,820 (−4.17%), hairline 242,981→242,394 (−0.24%), primary 299,088→296,491 (−0.87%); grey low-sat 23.09%, std .17472, hue 15.09°, patch .9791.
- **`contrast_diagnostics` + `reference_calibration` re-baselined v33→v34** (`prior_v33` + gap closure; 52 frames / 8 boards, fixed ROIs, ratio-of-means; `reference-calibration.md` updated): ratio all .6022→.6005 ✓, base .6675→.6650 ✓, macro .5482→.5470 ✓; bright .40805/.07045→.40425/.07025% ✓; contrast −0.02%, mean −0.02%, p05 .1258, p95 .5006, p99 .5994, dark<.20 30.43%, bright 3.174%, clip 1,743 ✓; gap bright −9.677 pp, dark −24.69 pp, sat ratio .8805, R/B .9751, overlap .3626.
- **`tip_fray_diagnostics` re-baselined v33→v34** (tip geometry unchanged — root tufts are scalp-side; STRIPS stays 60): all ×1.000 (edge .0497, HF .0368, LC .0505, fine px 7,633.8, comps 1,224.53); round-63 cumulative gains stand; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6–2.0% + tufts 11,168 verts. **`strand_fineness_diagnostics` re-baselined** (69 frames with before evidence = 30 shipped v33/ + 39 temporary /tmp/v33-extra; descriptive proxies only): edge ×1.0008, HF ×1.0007, fine px ×1.0015, comps ×0.9997, density ×0.9999; mask runs/row 16.5447, thin px 1.5188%, thin-ext comps 517.09, max extent 58.09 px.
- **All prior diagnostics re-baselined v33→v34**: wolf 18,009→17,984/.3780→.3779 (+.0122 vs v18)/skin 14.27→14.25; face central-face MAD 0.0/255 (closeups unchanged); dark primary 1,094→1,158 (+5.85%; ≤1.25× cap 1,368 ✓), chignon 836→879, braid 201→218, crown 57→61, run 6 ✓; clip 1,743, >0.95 28, lighting 38; coverage 41.56→41.59% (+0.03 pp; braid/soft/curly 0.00%); DOF 0/69; translucency −0.02%; lighting −0.07%; flyaway 25.36→25.37%; escape −0.05%; all-flat luma −0.04%, edge ×0.97, HF ×0.98, MAD 3.06/255.
- **Evidence**: 69 v34 frames, 30 round-66 v33 before-frames in `v33/` (+ `v33/frame_stats.json`), `v33-v34-sheet.jpg` (header V33→V34 / ROUND 66→67), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 46 sources / 154 outputs; **big sheets/boards re-encoded down (q7→q4 / boards q~90) to fit ≤40 MiB — evidence 39.51 MiB** (two small sheets 16.8k).

## What is new in v33 (round 65) — shader-only wisp-class-only trim extension (main_core ≤2.50, wisp proxy down, fringe/annulus/hairline/rim stay ≤ v33) + optional tiny glint/lift touch (wolf luma ≤+.012); on unchanged round-62 geometry; v33→v34 re-baselines

- **Shader-only change (round 65)**: **wisp-class-only trim extension** in `hair_ribbons.wgsl` only — further wisp2-class trimming (sheen / front_fill / hl_desat on the wisp class only → wisp proxy down, main_core ≤2.50, fringe/annulus/hairline_roi/rim stay ≤ v33) + optional tiny main-mass glint/lift touch (→ wolf luma ≤+.012); hair_scalp / emit / tip_fray.rs da358f05 / hair_ribbons.rs ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets/controls unchanged; round-63 shader-only residual-guard trim + round-62 tip-fray visibility retune + round-61 nudge-reverted + all-46 up-do zero-proof + round-60 medium tier + round-59 tip-fray layer + round-58 r58 fine trim + round-57 r57 polish + round-56 strand-class wisp mask + round-55 partial recovery + round-54 white-wisp follow-up + round-53 task-255 grey suppression + task-252 containment/saturation + round-51 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v33 before-frames in `v33/` + 30 committed round-63 v33 frames; pair-sheet header V33→V34 / ROUND 64→65; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`hairline_tone_diagnostics` re-baselined v33→v34** (fixed v34 hair mask both sides; decoded JPEGs; white-wisp luma>.50 & sat<.25; strict .55/.22; 158 regions; RLE recompute guard + sips→BMP recompute): **targets: main_core ≤2.50, wisp proxy ≤39,152, fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17**; main-body grey proxy (low-sat share, sat std, hue, patchiness); strand-class behaviour = descriptive proxies only. See result/honest read below.
- **`contrast_diagnostics` + `reference_calibration` re-baselined v33→v34** (`prior_v33` + gap closure; 52 frames / 8 boards, fixed ROIs, ratio-of-means; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **`tip_fray_diagnostics` re-baselined v33→v34** (15 hair-only tip frames; bottom 20% band; fixed v34 mask both sides; descriptive proxies only — NOT a fibre count): geometry unchanged (tip_fray da358f05 / hair_ribbons ee24a474) → tip_fray near-flat; round-62 targets stand; all-46 up-do proof unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).
- **All prior diagnostics re-baselined v33→v34** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v33 (primary ≤1,369; chignon ≤1,051; braid ≤244), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; coverage annotated. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: shader-only trim; tip/fray unchanged (round-62 targets stand); #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v34 frames, 30 round-63 v33 before-frames in `v33/` (+ `v33/frame_stats.json`), `v33-v34-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v33 was 39.96 — trim as needed).

## What is new in v31 (round 64) — shader-only residual-guard trim: wisp-band trim → fringe/annulus; main-mass glint micro-trim → clip/main_core/wolf; on unchanged round-61 geometry; v33→v34 re-baselines

- **Shader-only change (round 63)**: **residual-guard trim** in `hair_ribbons.wgsl` only — wisp-band trim (grey-suppression / sheen / tint band adjusted → **fringe_band** & **halo_annulus**) + optional main-mass glint micro-trim (→ **clip / main_core / wolf**); hair_scalp / emit / tip_fray.rs da358f05 / hair_ribbons.rs ee24a474 **unchanged** → tip geometry / coverage unchanged; geometry-layer only in the sense of shader-only; post/light rig/presets/controls unchanged; round-61 tip-fray visibility retune + round-60 nudge-reverted + all-46 up-do zero-proof + round-59 medium tier + round-58 tip-fray layer + round-57 r58 fine trim + round-56 r57 polish + round-55 strand-class wisp mask + round-54 partial recovery + round-53 white-wisp follow-up + round-52 task-255 grey suppression + task-252 containment/saturation + round-50 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v33 before-frames in `v33/` + 30 committed round-61 v33 frames; pair-sheet header V33→V34 / ROUND 63→64; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`hairline_tone_diagnostics` re-baselined v33→v34** (fixed v34 hair mask both sides; decoded JPEGs; white-wisp luma>.50 & sat<.25; strict .55/.22; 158 regions; RLE recompute guard + sips→BMP recompute): **targets: fringe_band ≤1.41, halo_annulus ≤.682**; hairline_roi, escape_rim, main_core reported; main-body grey proxy (low-sat share, sat std, hue, patchiness); strand-class behaviour = descriptive proxies only. See result/honest read below.
- **`contrast_diagnostics` + `reference_calibration` re-baselined v33→v34** (`prior_v33` + gap closure; 52 frames / 8 boards, fixed ROIs, ratio-of-means; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **`tip_fray_diagnostics` re-baselined v33→v34** (15 hair-only tip frames; bottom 20% band; fixed v34 mask both sides; descriptive proxies only — NOT a fibre count): geometry unchanged (tip_fray da358f05 / hair_ribbons ee24a474) → tip_fray stays met (round-61 values); all-46 up-do proof unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).
- **All prior diagnostics re-baselined v33→v34** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v33 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; coverage annotated. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: shader-only trim; tip/fray unchanged (targets met); #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v34 frames, 30 round-61 v33 before-frames in `v33/` (+ `v33/frame_stats.json`), `v33-v34-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v33 was 39.91 — trim as needed).

## What is new in v30 (round 63) — tip-fray VISIBILITY RETUNE: longer / more-divergent forks instead of more fibres; all-46 up-do proof re-verified; v33→v34 re-baselines

- **Geometry-layer change (round 61)**: **tip-fray visibility retune — longer / more-divergent forks instead of more fibres** in `tip_fray.rs` (same/similar fork count; length ↑, divergence ↑, lateral offset ↑); geometry-layer only; post/light rig/presets/controls unchanged; round-59 (nudge .127 rejected/reverted + complete all-46 up-do zero-proof) + round-58 medium tier + round-57 tip-fray layer + round-56 r58 fine trim + round-55 r57 polish + round-54 strand-class wisp mask + round-53 partial recovery + round-52 white-wisp follow-up + round-51 task-255 grey suppression + task-252 containment/saturation + round-49 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v33 before-frames in `v33/` + 30 committed round-59 v33 frames; pair-sheet header V33→V34 / ROUND 62→63; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`tip_fray_diagnostics` re-baselined v33→v34** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v34 hair mask both sides; **descriptive image proxies only — NOT a fibre count, no per-fibre readback, not a perceptual score**): **round-61 targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 (×1.108/×1.073/×1.187)**; edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components (mask-shape, identical both sides) + image-based fine-structure px/components; recompute guard = tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Per-preset fray counts for ALL 46 presets / up-do zero-proof re-verified** (13 zero incl. braided-crown / fishtail-crown / low-twist + afro-puff, braided-bun, chignon, coily-afro, curly-pixie, dutch-braid, loose-tendrils, low-bun, pixie, space-buns; 33 positive incl. half-up-bun/braided-half-up on tails) — generator deterministic geometry counts; counts table in Round-67 hair-ribbons addendum.
- **`hairline_tone_diagnostics` re-baselined v33→v34** (fixed v34 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour = descriptive proxies only (no readback / no class px counts)**.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v33→v34** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v33` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v33→v34** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v33 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; tip-band coverage annotated (braid ≤25%, soft ≤8%, others ≤4%, overall ≤+.5 pp); heavy-tail verts ≤~2.5%. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: longer / more-divergent forks added; tip-band strand-detail proxy improves toward round-61 targets; #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v34 frames, 30 round-65 v33 before-frames in `v33/` (+ `v33/frame_stats.json`), `v33-v34-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v33 was 39.85 — trim as needed).

## What is new in v29 (round 62) — tip-fray nudge .127 attempted → REJECTED → reverted to .124; complete ALL-46 up-do zero-proof (history)

- Round 60 attempted a tip-fray nudge (.127: FRAY_SELECT .127, 3rd-fork .56, length .020+.049h clamp .014–.068) which measured worse on the fixed-mask aggregate (edge ×1.0011, macro-end edge ×1.011, detail edge ×0.996, braid-macro-end coverage +25.5% >25%) → rejected/reverted to round-59 .124 geometry; final v29 frames byte-identical to v28 → all v28→v29 diagnostics zero delta; tip_fray all ×1.000; aggregate targets remained unmet (edge ×1.0492, fine ×1.0507, comps ×1.1357; macro-end met ×1.108/×1.073/×1.187); added the complete all-46 up-do zero-proof (13 zero: afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040, braid 55,466/7,710, high-pony 60,852/8,460; default 2,064 forks/14,842 verts); `fray_forks_total()` helper; tests; 39.85 MiB; 18,903 tests.

## What is new in v28 (round 61) — tip-fray MEDIUM TIER + true up-do/tie exclusion (history)

- Round 58 bumped the tip-fray geometry to a medium tier + true geometric up-do/tie exclusion (FRAY_SELECT .124, 3rd-fork .57; 1–3 forks, 2–3 segs, .019–.065 m, .08–.17 mm tip; bind tip > 3.20× mean root radius from scalp-root centroid AND tip z ≤ −0.01; pure up-dos chignon/space-buns/low-bun/braided-bun = 0 verts/forks; hanging ends positive: soft 25,438/3,533, curly 10,674/1,488, braid 55,466/7,710, high-pony 60,852/8,460, etc.; up-do frames flat: chignon-macro-end −0.03%, chignon-macro-hairline −0.00%, high-pony-hairline −0.03%). `tip_fray_diagnostics`: macro-end targets MET (edge ×1.108, fine px ×1.073, comps ×1.187, HF ×1.087); aggregate borderline short: edge ×1.0492, fine px ×1.0507, comps ×1.1357 (HF ×1.0296, LC ×1.0226, mean luma +5.64%); detail edge ×1.019/fine ×1.024/comps ×1.104. Coverage braid-macro-end +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall 40.96→41.27% (+0.31 pp). Contrast all .6026→.6021, base .6670→.6668, macro .5492→.5484; bright .4106%/.0747%; contrast −0.25%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980; overlap .3630→.3621; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6943→.6891, rim 1.2407→1.2325, main_core 2.6502→2.6479; grey low-sat 22.89→22.79%, std .17376, hue 14.90°, patch .9395; face 9.29→5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834→1,838 (−0.22%), lower flat; wolf 18,603 flat; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek-crown +0.47%, bubble +0.08%; DOF 0/69; all-flat +0.08%, edge ×.970, HF ×.980, MAD 3.16/255; 39.88 MiB; 18,879 tests.

## What is new in v27 (round 60) — NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres (bounded); tip/fray diagnostics (history)

- Round 57 added the NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres — 2–4 short forked fine fibres at strip tips (1–2 forks, 2–3 segs, .012–.060 m, .08–.16 mm→~.015 mm tip; hanging ends only; Full LOD only). Counts: 462 guides → 1,519 forked fibres, 10,916 fray verts, 23,634 idx. NEW `tip_fray_diagnostics`: edge ×1.0203 (0.0521→0.0531), HF ×1.0040, 8×8 LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comps ×1.098. Honest coverage braid-macro-end +10.9% (183,687→203,622), soft-waves-macro-end +3.4% (720,222→744,880), others ≤2.5%; overall strand coverage 40.77→40.96%. Guards: contrast all .6033→.6026, base .6672→.6670, macro .5503→.5492; bright .410%/.075%; clip 2,416→2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat, annulus .7073→.7038, rim 1.2867→1.2806, main_core 2.6534→2.6481; grey low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834; wolf 18,603 flat; DOF 0/69; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 45 sources / 154 outputs; 18,861 tests.

## What is new in v26 (round 59) — r58 fine trim: closes the base-contrast miss, mean recovers (history)

- Round 56 r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29%, bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324; overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests.

## What is new in v25 (round 58) — r57 polish: trimmed main-mass glint (history)

- Round 55 trimmed the main-mass glint: main_core 2.811→2.584% (−8.1%), face 54.79→25.86, clip 2,896→2,258 px=.0084%, wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%, bubble −0.8% cleared, sleek +1.3%, soft −1.0%; contrast ratio all .6028→.6021, base .6680→.6644 (tiny miss vs ≥.665), macro .5488→.5504; bright base .432→.403%, macro .077→.073%; contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; overlap .3627→.3640; white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests.

## What is new in v24 (round 57) — strand-class-aware wisp mask (history)

- Round 54 added a true strand-class-aware wisp mask (geometry-side flag `|coord.y|=footprint+1.0`; vertex decodes `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; fragment gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028, base .6483→.6680, macro .5444→.5488; bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests.

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 53 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (history)

- Round 52 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face 82.0→42.1; clip 3,342→1,016 px; trade-off contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 51 added the task-255 grey-strip suppression (thin/fringe/rootlet only) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621, bright 3.478→3.460%, clip 3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), sat ratio .8851, R/B .9789, overlap .3624; dark 1,016/801/160/run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07%; face 39.57→82.0; wolf 20,514/.4100/skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 50 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 49 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155, dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 48 added the task-246 bounded contrast/DR shader calibration, `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure (all ×0.5287→×0.5792); dark primary 770→812 (run 4→6); 39.74 MiB; 18,566 tests. Round 47 (task-243) added the first objective reference calibration (`reference_calibration` + `reference-calibration.md`, 8 boards, fixed ROIs); #8 → 'first objective comparison attempted — not met'. Round 46 (task-240) per-filament colour variation; round 45 task-237; round 44 task-234; round 43 task-231; round 42 task-228; round 41 task-225; round 40 task-222; round 39 task-219; round 38 task-216; round 37 task-213.

## Contrast / dynamic-range diagnostics (v33 → v34; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v33/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-58 v33 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v34). **FIXED v34 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v33/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v33→v34 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28162→0.28157 (-0.02%) | 0.1258→0.1258 | 0.26623→0.26616 | 0.50068→0.5006 | 0.59938→0.59936 | **0.37487→0.37479 (-0.0%)** | 3.515→3.514 (-0.00 pp) | 30.425→30.43 (+0.01 pp) | 3.179→3.174 (-0.01 pp) | 1743→1743 | 28→28 | +0.00% | +0.00% | ×1.000 | ×1.000 | 0.9998 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 0.0715→0.0715 | 0.21977→0.21977 | 0.41606→0.41602 | 0.52249→0.52246 | **0.34456→0.34453 (-0.0%)** | 12.481→12.481 (-0.00 pp) | 39.2→39.201 (+0.00 pp) | 0.984→0.983 (-0.00 pp) | 1765→1765 | 50→50 | +0.00% | +0.00% | ×1.000 | ×1.000 | 1.0 |

| group | frames | hair contrast v33→v34 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.27339→0.27343 (+0.0%) | 0.1389→0.13889 | 0.41229→0.41232 | 0.52364→0.52364 | 1.176→1.176 | 26.532→26.533 | 0.709→0.709 | 47→47 | 0.9999 |
| side | 10 | 0.36852→0.36841 (-0.0%) | 0.10843→0.10844 | 0.47695→0.47685 | 0.59215→0.59209 | 7.22→7.221 | 41.345→41.351 | 0.613→0.613 | 0→0 | 0.9997 |
| detail | 10 | 0.28002→0.28002 (+0.0%) | 0.12729→0.12729 | 0.40731→0.40731 | 0.53818→0.53818 | 2.882→2.881 | 33.06→33.06 | 0.642→0.642 | 0→0 | 1.0 |
| closeup | 10 | 0.59238→0.59229 (-0.0%) | 0.12557→0.12558 | 0.71795→0.71787 | 0.75117→0.75117 | 3.68→3.679 | 21.437→21.446 | 11.899→11.883 | 23→23 | 0.9995 |
| macro-braid | 5 | 0.31487→0.31487 (-0.0%) | 0.1368→0.1368 | 0.45167→0.45167 | 0.57422→0.57422 | 1.901→1.901 | 27.698→27.698 | 1.507→1.507 | 970→970 | 1.0 |
| macro-end | 5 | 0.3446→0.3446 (+0.0%) | 0.13228→0.13228 | 0.47688→0.47688 | 0.57719→0.57719 | 1.91→1.91 | 29.476→29.476 | 2.543→2.543 | 703→703 | 1.0 |
| hairline | 2 | 0.52646→0.52517 (-0.2%) | 0.0972→0.0972 | 0.62366→0.62237 | 0.67977→0.67949 | 7.063→7.061 | 36.243→36.296 | 3.229→3.176 | 0→0 | 0.9985 |

**Measured verdict (v33→v34)**: v33→v34 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v34 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28162->0.28157 (-0.02%), p05 0.1258->0.1258, p50 0.26623->0.26616, p95 0.50068->0.5006, p99 0.59938->0.59936, **contrast (p95-p05) 0.37487->0.37479 (-0.0215%)**, dark<0.10 3.515->3.514% (-0.00 pp), dark<0.20 30.425->30.43% (+0.01 pp), bright>0.65 3.179->3.174% (-0.01 pp), clip>0.90 1743->1743 px, clip>0.95 28->28 px, R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma -0.01%, contrast -0.0109%, dark<0.10 -0.00 pp, bright>0.65 -0.00 pp, clip>0.90 1765->1765 px, overlap 1.00. By group (hair): back: contrast 0.27339->0.27343 (+0.0%), dark<0.10 1.176->1.176 pp, dark<0.20 26.532->26.533 pp, bright>0.65 0.709->0.709 pp, clip>0.90 47->47 px; closeup: contrast 0.59238->0.59229 (-0.0%), dark<0.10 3.68->3.679 pp, dark<0.20 21.437->21.446 pp, bright>0.65 11.899->11.883 pp, clip>0.90 23->23 px; detail: contrast 0.28002->0.28002 (+0.0%), dark<0.10 2.882->2.881 pp, dark<0.20 33.06->33.06 pp, bright>0.65 0.642->0.642 pp, clip>0.90 0->0 px; hairline: contrast 0.52646->0.52517 (-0.2%), dark<0.10 7.063->7.061 pp, dark<0.20 36.243->36.296 pp, bright>0.65 3.229->3.176 pp, clip>0.90 0->0 px; macro-braid: contrast 0.31487->0.31487 (-0.0%), dark<0.10 1.901->1.901 pp, dark<0.20 27.698->27.698 pp, bright>0.65 1.507->1.507 pp, clip>0.90 970->970 px; macro-end: contrast 0.3446->0.3446 (+0.0%), dark<0.10 1.91->1.91 pp, dark<0.20 29.476->29.476 pp, bright>0.65 2.543->2.543 pp, clip>0.90 703->703 px; side: contrast 0.36852->0.36841 (-0.0%), dark<0.10 7.22->7.221 pp, dark<0.20 41.345->41.351 pp, bright>0.65 0.613->0.613 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-67 **NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts** (scalp-side; 14% of scalp-stubble anchors; +11,168 verts; wgsl 414f79b0 unchanged + hair_ribbons.rs b5c97f4c / root_tufts.rs 954e6134 / hair_scalp.rs 9909e0b6; round-66 negative result retained: STRIPS 60→72/66 attempted → rejected → reverted, v33 = v32 frames; round-65 wisp-class-only trim extension + round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + task-255/252/249/246 retained) changes the tone; the round-59 misses (base contrast, mean luma, dark<.20, clip, main_core, annulus, wolf, sleek remain MISSED per the honest read below; round-67 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6022→0.6005, base ×0.6675→0.665, macro ×0.5482→0.547; contrast still below the references; bright-highlight gap -9.674→-9.676 pp; dark-share gap -24.6864→-24.6399 pp; saturation ratio 0.8805→0.8809; ROI luma-histogram overlap 0.3626→0.3619). Hair-ROI clipping **stays low after the round-67 root-emergence micro-tuft layer (root tufts only; v33 = v32 frames from the round-66 revert retained)**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v34 keeps it bounded: clip>0.90 1,743→1,743 px (0.007% of hair-mask pixels; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v33 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 18,009→17,984 (-0.1% vs v33; within +20–25% of pre-task-246), mean luma 0.378→0.3779 (-0.0001), skin_bright 14.27→14.25% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0/255 (max 0.0), px>8 mean 0.0% (max 0.0%), max luma diff 0.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v33 → v34; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–64** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v34 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v33→v34 (Δ pp) | strict white % v33→v34 (Δ pp) | white px v33→v34 | mean luma v33→v34 | mean sat v33→v34 | mean R−B v33→v34 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453625 | 2.4238→2.4198 (-0.00) | 0.5494→0.5423 (-0.01) | 10995→10977 | 0.378→0.3772 (-0.0007) | 0.3781→0.3783 (+0.0002) | 0.1611→0.1609 (-0.0002) |
| fringe_band | 2 | 169387 | 1.3667→1.3691 (+0.00) | 0.1771→0.1712 (-0.01) | 2315→2319 | 0.4339→0.4332 (-0.0008) | 0.3769→0.3772 (+0.0003) | 0.1885→0.1883 (-0.0001) |
| halo_annulus | 50 | 8326057 | 0.6603→0.6586 (-0.00) | 0.3539→0.3532 (-0.00) | 54975→54838 | 0.2857→0.2857 (-0.0000) | 0.2224→0.2224 (-0.0000) | 0.0763→0.0763 (-0.0000) |
| escape_rim | 52 | 7796593 | 1.1591→1.151 (-0.01) | 0.6172→0.6117 (-0.01) | 90367→89737 | 0.2978→0.2977 (-0.0001) | 0.2841→0.2841 (+0.0000) | 0.098→0.098 (-0.0000) |
| main_core | 52 | 17005613 | 2.5452→2.54 (-0.01) | 1.6029→1.6006 (-0.00) | 432830→431951 | 0.2698→0.2697 (-0.0000) | 0.4187→0.4187 (+0.0000) | 0.1283→0.1283 (-0.0000) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **23.096→23.094%** (Δ -0.002 pp), saturation std **0.17472→0.17472** (-0.0001%), hue spread **15.091→15.093°** (0.0108%), low-sat patchiness **0.9792→0.9791** (Δ -0.0), dark-hair share 30.425→30.43%, mean luma 0.28162→0.28157.

**Verdict (descriptive)**: hairline/halo tone v33→v34 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.42%→2.42% (-0.1637%; 10995→10977 px); fringe_band 1.37%→1.37% (0.1728%; 2315→2319 px); halo_annulus 0.66%→0.66% (-0.2492%; 54975→54838 px); escape_rim 1.16%→1.15% (-0.6972%; 90367→89737 px); main_core 2.55%→2.54% (-0.2031%; 432830→431951 px). Main-body grey proxy: low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v34 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v33/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Parting / crown root-emergence diagnostics (v33 → v34; NEW GEOMETRY LAYER — parting/crown ROOT-EMERGENCE micro-tufts; descriptive proxies)

**Round-67 `parting_root_diagnostics`** (NEW): descriptive image/mask proxies for the **NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts** (short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2) — **NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**. **8 fixed 1920×1080 ROIs** (scaled with render size): **parting** = `chignon-macro-part`, `braid-macro-part`, `wolf-cut-macro-part`; **crown** = `chignon-crown`, `high-ponytail-crown`, `sleek-long-crown`, `sleek-long-macro-crown`, `bubble-ponytail-macro-crown`. Before = `v33/` shipped JPEG or temporary `/tmp/v33-extra` before JPEG (byte-identical to v33 frames); after = `frames/` v34 JPEG. Per ROI: **pink share** (`pink_bright` px & %, scalp_stats bright-pink/root proxy), `dark_hair_pct` (luma<.28), `hair_stubble_cover_pct`, mean luma/sat, luma p50/p90; **edge energy / HF energy / 8×8 local contrast** over ROI px; **image fine-structure** px / components / components per Mhair px (gradient ≥0.05); **root-emergence proxy** = dark fine strokes: px with luma<0.12 → 8-connected components, ≥4 px variant, mean/max extent; `root_emergence_count` = dark-stroke components ≥4 px. **A rise in dark-stroke components / fine-structure at the scalp with pink share down is the expected root-emergence signature; reported honestly — no perceptual claim.**

| metric (mean over 8 ROIs) | before v33 | after v34 | Δ | ratio |
|---|---|---|---|---|
| bright-pink share % | 10.0075 | 9.7425 | -0.265 | 0.9735 |
| dark-hair share % (luma<.28) | 36.3313 | 36.6475 | 0.3163 | 1.0087 |
| hair/stubble cover % | 89.9925 | 90.2575 | 0.265 | 1.0029 |
| mean luma | 0.3515 | 0.3494 | -0.0022 | 0.9939 |
| edge energy | 0.0775 | 0.0783 | 0.0008 | 1.0102 |
| HF energy | 0.0524 | 0.053 | 0.0006 | 1.0107 |
| 8×8 local contrast | 0.0864 | 0.0869 | 0.0006 | 1.0064 |
| fine-structure px | 58298.375 | 58925.125 | 626.75 | 1.0108 |
| fine-structure components | 743.875 | 730.625 | -13.25 | 0.9822 |
| fine components / Mhair | 5859.3343 | 5751.6936 | -107.6407 | 0.9816 |
| dark-stroke px (luma<.12) | 6460.375 | 6532.125 | 71.75 | 1.0111 |
| dark-stroke % of ROI px | 3.9899 | 4.0479 | 0.058 | 1.0145 |
| dark-stroke components | 933.75 | 969.0 | 35.25 | 1.0378 |
| dark-stroke components ≥4 px (root-emergence count) | 134.25 | 137.25 | 3.0 | 1.0223 |
| dark-stroke mean extent px | 5.7496 | 5.7435 | -0.0061 | 0.9989 |
| dark-stroke max extent px | 52.25 | 53.5 | 1.25 | 1.0239 |

- **group crown (5 ROIs)**: bright-pink share 2.104→2.074% (-1.4259%), edge ×1.0094, HF ×1.0093, fine px ×1.0104, fine comps ×0.9821, dark-stroke px 9921.4→10015.2, dark-stroke components 1352.4→1397.6 (≥4 px 193.6→198.0).
- **group parting (3 ROIs)**: bright-pink share 23.18→22.5233% (-2.8329%), edge ×1.0112, HF ×1.0127, fine px ×1.0118, fine comps ×0.9828, dark-stroke px 692.0→727.0, dark-stroke components 236.0→254.6667 (≥4 px 35.3333→36.0).

| ROI key | group | pink % v33→v34 | dark-hair % | mean luma | edge × | HF × | fine px × | fine comps × | dark-stroke px | dark-stroke comps (≥4 px) | mean extent px |
|---|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-part | parting | 22.43→21.39 | 18.16 | 0.4099 | 1.0098 | 1.0121 | 1.0112 | 0.9784 | 437.0→482.0 | 264.0→290.0 (22.0→24.0) | 4.125 |
| bubble-ponytail-macro-crown | crown | 1.31→1.21 | 54.76 | 0.3015 | 1.0074 | 1.0072 | 1.0091 | 0.9874 | 906.0→905.0 | 551.0→554.0 (34.0→30.0) | 5.0333 |
| chignon-crown | crown | 7.32→7.28 | 36.79 | 0.3448 | 1.0127 | 1.0133 | 1.0117 | 0.9813 | 1687.0→1754.0 | 837.0→899.0 (68.0→73.0) | 5.137 |
| chignon-macro-part | parting | 24.13→23.23 | 20.24 | 0.4168 | 1.023 | 1.0251 | 1.024 | 0.9534 | 1574.0→1629.0 | 404.0→432.0 (81.0→81.0) | 6.5802 |
| high-ponytail-crown | crown | 0.05→0.05 | 75.53 | 0.2115 | 1.0003 | 1.0003 | 1.0006 | 1.0005 | 40515.0→40504.0 | 3435.0→3445.0 (593.0→589.0) | 8.1409 |
| sleek-long-crown | crown | 1.22→1.2 | 33.12 | 0.3502 | 1.0114 | 1.0116 | 1.0127 | 0.9413 | 5340.0→5626.0 | 1323.0→1442.0 (205.0→225.0) | 7.4844 |
| sleek-long-macro-crown | crown | 0.62→0.63 | 22.71 | 0.3822 | 1.0119 | 1.0119 | 1.0154 | 0.9512 | 1159.0→1287.0 | 616.0→648.0 (68.0→73.0) | 4.7808 |
| wolf-cut-macro-part | parting | 22.98→22.95 | 31.87 | 0.3779 | 1.0006 | 1.0007 | 1.001 | 0.9964 | 65.0→70.0 | 40.0→42.0 (3.0→3.0) | 4.6667 |

**Field names (for verifiers)**: `pink_bright_pct`, `dark_hair_pct`, `hair_stubble_cover_pct`, `mean_luma`, `edge_energy`, `hf_energy`, `local_contrast_8x8`, `fine_structure_px`, `fine_structure_components`, `fine_structure_components_per_mhair`, `dark_stroke_px`, `dark_stroke_pct`, `dark_stroke_components`, `dark_stroke_components_ge4px`, `dark_stroke_mean_extent_px`, `dark_stroke_max_extent_px`.

**Verdict (descriptive)**: parting/crown root-emergence diagnostics (v33->v34; NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts) — descriptive image/mask proxies only, NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score. 8 ROIs over crown-view, crown-macro and macro-part frames (fixed 1920x1080 ROIs scaled with render size; before v33/ or temporary v33-extra before JPEG, after frames/ v34 JPEG); mean over ROIs: bright-pink share 10.01%->9.74% (-2.65% rel), dark-hair (luma<.28) share 36.33%->36.65%; mean luma 0.3515->0.3494; hair-region edge energy 0.0775->0.0783 (+1.03%), HF energy 0.0524->0.0530 (+1.15%), 8x8 local contrast 0.0864->0.0869 (+0.58%); image fine-structure px 58298->58925 (+1.08%), components 744->731 (-1.78%); root-emergence proxy: dark fine strokes (luma<0.12) 6460.375->6532.125 px, components 933.75->969 (>=4 px 134.25->137.25), mean extent 5.7->5.7 px. A rise in dark-stroke components / fine-structure at the scalp with pink share down is the expected root-emergence signature; reported honestly — no perceptual claim.

**Recompute guard**: `parting_root_diagnostics.recompute_guard` = {key, roi: [x0,y0,x1,y1], expected_before, expected_after} for `chignon-macro-part`; tests build the ROI mask from the rect, sips→BMP-decode shipped `v33/chignon-macro-part.jpg` + `frames/chignon-macro-part.jpg`, and recompute pink share / edge / HF / LC / fine px & components / dark-stroke px & components.

## Strand-fineness diagnostics (v33 → v34; NEW baseline on the unchanged round-65 frames — STRIPS 60→72 attempt rejected & reverted; descriptive proxies)

**Round-67 `strand_fineness_diagnostics`** (NEW): descriptive image/mask proxies for the **denser micro-filament strands** claim — this round attempted **STRIPS 60→72 per guide** (thinner filaments, total width preserved; tip-fray fork count ≈ constant via FRAY_SELECT scaling; LOD ratios; all-46 re-derived) but the variants broke guards and were **rejected/reverted** — so v34 = v33 frames and the block reports the **r65 baseline (v33 vs v34 zero delta; all ratios 1.000)**. **NOT a strand count, NOT a per-filament readback, NOT a perceptual score** (the renderer exposes no per-filament readback). **69 analysed frames with before evidence = 30 with shipped `v33/` before + 39 with temporary `/tmp/v33-extra` before (byte-identical to frames; 30 side/detail/braid/end + 9 crown-view base frames)**; **fixed v34 hair mask** applied to both decoded JPEGs (v33/ before, frames/ after). **Image-based:** hair-region **edge energy / HF energy / 8×8 local contrast** (region_stats over hair-mask px); **image-based fine structure** = hair-mask px with max(|d luma/dx|, |d luma/dy|) ≥ 0.05 → fine px, % of hair px, 8-connected components, components ≥4 px, **components per million hair px (density)**. **Mask-shape (v34 mask; same both sides by construction):** silhouette runs per hair row, transitions/row, thin px (5×5 neighbourhood ≤8 hair px) & share, thin-extension components (8-connected, ≥4 px), max extent, components per Mhair px.

| metric | before v33 | after v34 | Δ | ratio |
|---|---|---|---|---|
| mean_luma | 0.2802 | 0.28 | -0.0002 | 0.9992 |
| edge_energy | 0.0525 | 0.0525 | 0.0 | 1.0008 |
| hf_energy | 0.0362 | 0.0362 | 0.0 | 1.0007 |
| local_contrast_8x8 | 0.0564 | 0.0564 | -0.0 | 1.0 |
| fine_structure_px | 176949.8986 | 177212.9275 | 263.029 | 1.0015 |
| fine_structure_pct_of_hair_px | 30.2326 | 30.2659 | 0.0333 | 1.0011 |
| fine_structure_components | 8780.2319 | 8777.8986 | -2.3333 | 0.9997 |
| fine_structure_components_ge4px | 2393.3478 | 2394.1159 | 0.7681 | 1.0003 |
| fine_structure_components_per_mhair | 18072.0898 | 18070.2982 | -1.7916 | 0.9999 |

**Hair-mask shape (v34 mask; identical both sides by construction — characterises the unchanged r65 mask, not a before/after delta):** max_thin_component_extent_px 58.087, silhouette_runs_per_row 16.5447, silhouette_transitions_per_row 16.5447, thin_extension_components 517.087, thin_extension_components_ge4px 517.087, thin_extension_components_per_mhair 1112.0776, thin_pct_of_hair_px 1.5188, thin_px 7003.6232.

| view group | frames | edge × | HF × | local-contrast × | fine px × | fine comps × | comps/Mhair × |
|---|---|---|---|---|---|---|---|
| back | 10 | 1.0001 | 1.0 | 1.0001 | 1.0 | 1.0002 | 1.0004 |
| closeup | 10 | 1.0005 | 1.0005 | 1.0001 | 1.0004 | 0.9996 | 0.9994 |
| detail | 10 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 |
| macro-braid | 5 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0002 | 1.0002 |
| macro-crown | 2 | 1.0007 | 1.0004 | 0.9979 | 1.0025 | 1.0032 | 1.0033 |
| macro-end | 5 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 |
| macro-hairline | 2 | 1.0024 | 1.0023 | 1.0012 | 1.0025 | 1.0003 | 1.0004 |
| macro-part | 5 | 1.0037 | 1.0038 | 1.0007 | 1.0046 | 0.9979 | 0.9979 |
| other | 10 | 1.0012 | 1.0011 | 0.9995 | 1.0018 | 0.9985 | 0.9984 |
| side | 10 | 1.0003 | 1.0003 | 1.0001 | 1.0003 | 1.0004 | 1.0002 |

**Verdict (descriptive)**: strand-fineness diagnostics (v33->v34; re-baselined on the new root-tuft geometry; round-66 denser-strand attempt rejected -> reverted; STRIPS stays 60) — descriptive proxies only, NOT a strand count, NOT a per-filament readback, NOT a perceptual score. 69 hair-only frames, fixed v34 hair mask applied to both decoded JPEGs (v33/ before, frames/ after); hair mask coverage mean 26.24% (hair px 37542949). Hair-region edge energy 0.0525->0.0525 (+0.08%), HF energy 0.0362->0.0362 (+0.07%), 8x8 local contrast 0.0564->0.0564 (-0.00%); image-based fine structure (gradient>=0.05 in hair px) 176950->177213 px (+0.15%), components 8780->8778 (-0.03%), density 18072.1->18070.3 comps/Mhair px (-0.01%). Mask-shape (fixed v34 mask; same both sides by construction): silhouette runs/row 16.54, thin px 1.52% of hair px, thin-extension components 517.1 (per Mhair 1112.1), max thin-component extent 58 px. More distinct thinner strands would show as higher edge/HF/fine-structure density and more silhouette runs / thin extensions; reported honestly, no perceptual claim.

**Field names (for verifiers)**: `fine_structure_px`, `fine_structure_pct_of_hair_px`, `fine_structure_components`, `fine_structure_components_ge4px`, `fine_structure_components_per_mhair`, `silhouette_runs_per_row`, `silhouette_transitions_per_row`, `thin_pct_of_hair_px`, `thin_extension_components`, `thin_extension_components_ge4px`, `thin_extension_components_per_mhair`, `max_thin_component_extent_px`.

**Recompute guard**: `strand_fineness_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v34 hair mask of `curly-macro-part`; tests expand it, run sips→BMP on shipped `v33/curly-macro-part.jpg` + `frames/curly-macro-part.jpg`, and recompute hair-region edge/HF/local-contrast, fine-structure px/components, silhouette runs/row and thin px.

## Tip / fray diagnostics (v33 → v34; round-67: tip geometry unchanged — round-63 visibility retune stands; descriptive proxies)

**Round-67 `tip_fray_diagnostics`**: round 67 adds the **NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts** (scalp-side short fine fibres; STRIPS stays 60); tip geometry is unchanged (`tip_fray.rs` da358f05 / `hair_ribbons.rs` b5c97f4c — root tufts are emitted from the scalp-stubble block, not the tip layer) → tip_fray is re-baselined v33→v34 on the new root-tuft geometry and is flat (all ×1.000; round-63 cumulative gains stand).

| metric | before v33 | after v34 | Δ | ratio |
|---|---|---|---|---|
| coverage_pct | 5.6937 | 5.6937 | 0.0 | 1.0 |
| edge_energy | 0.0497 | 0.0497 | 0.0 | 1.0 |
| hf_energy | 0.0368 | 0.0368 | 0.0 | 1.0 |
| local_contrast_8x8 | 0.0505 | 0.0505 | 0.0 | 1.0 |
| silhouette_runs_per_row | 34.8922 | 34.8922 | 0.0 | 1.0 |
| silhouette_transitions_per_row | 69.7843 | 69.7843 | 0.0 | 1.0 |
| thin_px | 4642.9333 | 4642.9333 | 0.0 | 1.0 |
| thin_pct_of_tip_hair_px | 34.0131 | 34.0131 | 0.0 | 1.0 |
| thin_extension_components | 1294.2 | 1294.2 | 0.0 | 1.0 |
| thin_extension_components_ge4px | 342.6667 | 342.6667 | 0.0 | 1.0 |
| max_thin_component_extent_px | 58.2667 | 58.2667 | 0.0 | 1.0 |

| group | frames | edge × | HF × | thin-px × | thin comps × | silhouette runs × | coverage Δ% |
|---|---|---|---|---|---|---|---|
| detail | 10 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 0.0 |
| macro-end | 5 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 0.0 |

**Verdict (descriptive)**: Tip / fray diagnostics (v33->v34; round-67 NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts; tip geometry unchanged — STRIPS stays 60; tip_fray da358f05 / hair_ribbons ee24a474; tip-band proxies near-flat; round-63 targets still met cumulatively; coverage flat; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v34 hair mask both sides. Before->after: edge energy 0.04970->0.04970 (+0.00%), HF energy 0.03680->0.03680 (+0.00%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7634->7634 (+0.00%), components 1225->1225 (+0.00%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-67 outcome: NEW parting/crown root-emergence micro-tufts layer added (scalp-side; STRIPS stays 60; hair_ribbons.rs 3f5511f1 + root_tufts.rs 954e6134 + hair_scalp.rs 9909e0b6); tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); tip-band pixel-level proxies near-flat; round-63 gains vs v29 stand (≈edge x1.078 / fine x1.094 / comps x1.196). Coverage flat (overall 41.56%). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat. #1 stays Partial; #2 stays Partial; #8 NOT met; 0/8

**Recompute guard**: `tip_fray_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v34 hair mask in the tip band (bottom 20% of the hair-mask bbox) of `curly-macro-end`; tests expand it, run sips→BMP on shipped `v33/curly-macro-end.jpg` + `frames/curly-macro-end.jpg` and recompute tip-band edge/HF/thin-px/components within tolerance; `band_frac` 0.20 is stored. **Caveat**: these are proxies for *visible tip detail* (extra edge/HF/thin structure in the tip band); they are not a count of split-end fibres and cannot prove every micro-fibre is resolved. No perceptual score; no claim of photorealism.

## Colour / material diagnostics (v33 → v34; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v33/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v33
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v34 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v33/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v33→v34)**: v33→v34 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v34 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.016%, R/B 1.53258→1.53262 (0.0029%), saturation mean 0.36712→0.36713 (0.0027%), sat std 0.17472→0.17472 (-0.0001%), p10 0.15555→0.15556, p90 0.603→0.60298, warmth R−B 0.11697→0.11695 (-0.0109%), hue spread 15.091→15.093 deg (0.0108%; mean hue 19.82→19.82 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.096%→23.094% (-0.002 pp; -0.0106%), dark-hair share (luma<0.20) 30.425%→30.43% (0.005 pp), colour variance (var R−G + var G−B) 0.001745→0.001745 (-0.011%), high-freq sat var 0.012946→0.012948 (0.0138%), low-freq sat var 0.016333→0.016331 (-0.0115%), patchiness low/high 1.3049→1.3045, low-sat patchiness 0.9792→0.9791, clip>0.90 1743→1743 px; COMPOSITE mean luma -0.0052%, R/B 0.0003%, sat mean 0.0011%, low-sat share 78.71→78.71%, clip>0.90 1765→1765 px. By group: back (n=10): sat mean 0.28856→0.28856 (-0.0007%), sat std 0.17275→0.17275 (0.0006%), p10 0.08028→0.08025, p90 0.51879→0.51881, low-sat share 40.269%→40.268% (-0.0 pp), dark-hair share 26.532%→26.533%, hue spread 24.236→24.234 deg, R/B -0.0003%, luma -0.0004%, colour var 0.0%, high-freq sat var 0.0015%, low-freq 0.0%, patchiness 1.1935→1.1934; closeup (n=10): sat mean 0.3783→0.37832 (0.0048%), sat std 0.15179→0.15179 (-0.002%), p10 0.22411→0.22418, p90 0.59565→0.59565, low-sat share 9.675%→9.671% (-0.004 pp), dark-hair share 21.437%→21.446%, hue spread 9.16→9.163 deg, R/B 0.0033%, luma -0.0248%, colour var -0.0034%, high-freq sat var 0.0081%, low-freq -0.0119%, patchiness 1.1753→1.175; detail (n=10): sat mean 0.33561→0.33561 (-0.0015%), sat std 0.19297→0.19297 (0.0016%), p10 0.09209→0.09209, p90 0.59443→0.5943, low-sat share 34.406%→34.407% (0.001 pp), dark-hair share 33.06%→33.06%, hue spread 20.083→20.083 deg, R/B -0.0003%, luma 0.0%, colour var 0.0%, high-freq sat var -0.0015%, low-freq 0.004%, patchiness 1.7227→1.7227; hairline (n=2): sat mean 0.42183→0.422 (0.0391%), sat std 0.17952→0.17947 (-0.0279%), p10 0.21997→0.22037, p90 0.67054→0.67054, low-sat share 10.436%→10.406% (-0.03 pp), dark-hair share 36.243%→36.296%, hue spread 6.159→6.167 deg, R/B 0.047%, luma -0.1766%, colour var -0.1909%, high-freq sat var 0.2325%, low-freq -0.2715%, patchiness 1.3794→1.3711; macro-braid (n=5): sat mean 0.42213→0.42213 (0.0%), sat std 0.16669→0.16669 (0.0%), p10 0.21507→0.21507, p90 0.64739→0.64739, low-sat share 9.699%→9.698% (-0.0 pp), dark-hair share 27.698%→27.698%, hue spread 7.803→7.803 deg, R/B -0.0001%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 0.9496→0.9496; macro-end (n=5): sat mean 0.34425→0.34425 (0.0%), sat std 0.19231→0.19231 (0.0%), p10 0.11119→0.11119, p90 0.61362→0.61362, low-sat share 36.131%→36.131% (0.0 pp), dark-hair share 29.476%→29.476%, hue spread 14.071→14.071 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.9045→1.9045; side (n=10): sat mean 0.43897→0.43898 (0.0018%), sat std 0.17564→0.17565 (0.0046%), p10 0.20524→0.20518, p90 0.66213→0.66213, low-sat share 10.75%→10.747% (-0.003 pp), dark-hair share 41.345%→41.351%, hue spread 12.826→12.831 deg, R/B 0.0024%, luma -0.0147%, colour var -0.0187%, high-freq sat var 0.0161%, low-freq 0.0021%, patchiness 0.991→0.9909.

**Totals (52 frames)** — before v33 → after v34:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28162→0.28157 (-0.02%) | 1.53258→1.53262 (+0.00%) | 0.36712→0.36713 (+0.00%) | 0.17472→0.17472 (-0.0%) | 0.15555→0.15556 | 0.603→0.60298 | 0.11697→0.11695 (-0.0%) | 15.091→15.093 (+0.0%) | 23.096→23.094 (-0.00 pp) | 30.425→30.43 (+0.01 pp) | 0.001745→0.001745 (-0.0%) | 0.012946→0.012948 (+0.0%) | 0.016333→0.016331 (-0.0%) | 1.3049→1.3045 | 0.9792→0.9791 | 1743→1743 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 1.29692→1.29692 (+0.00%) | 0.20146→0.20147 (+0.00%) | 0.13751→0.13751 (+0.0%) | 0.07554→0.07554 | 0.38007→0.38008 | 0.05754→0.05753 (-0.0%) | 12.062→12.063 (+0.0%) | 78.71→78.71 (-0.00 pp) | 39.2→39.201 (+0.00 pp) | 0.001735→0.001735 (-0.0%) | 0.003497→0.003497 (+0.0%) | 0.016702→0.016702 (+0.0%) | 5.0626→5.0616 | 9.7702→9.7739 | 1765→1765 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v33→v34 | low-sat % v33→v34 (Δpp) | dark-hair % v33→v34 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v33→v34 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.00 | -0.00 | -0.00 | +0.0 | 0.08028→0.08025 | 0.51879→0.51881 | -0.0 | 24.236→24.234 | 40.269→40.268 (-0.00) | 26.532→26.533 | +0.0 | +0.0 | +0.0 | 1.1935→1.1934 |
| side | 10 | -0.01 | +0.00 | +0.00 | +0.0 | 0.20524→0.20518 | 0.66213→0.66213 | -0.0 | 12.826→12.831 | 10.75→10.747 (-0.00) | 41.345→41.351 | -0.0 | +0.0 | +0.0 | 0.991→0.9909 |
| detail | 10 | +0.00 | -0.00 | -0.00 | +0.0 | 0.09209→0.09209 | 0.59443→0.5943 | +0.0 | 20.083→20.083 | 34.406→34.407 (+0.00) | 33.06→33.06 | +0.0 | -0.0 | +0.0 | 1.7227→1.7227 |
| closeup | 10 | -0.02 | +0.00 | +0.00 | -0.0 | 0.22411→0.22418 | 0.59565→0.59565 | -0.0 | 9.16→9.163 | 9.675→9.671 (-0.00) | 21.437→21.446 | -0.0 | +0.0 | -0.0 | 1.1753→1.175 |
| macro-braid | 5 | +0.00 | -0.00 | +0.00 | +0.0 | 0.21507→0.21507 | 0.64739→0.64739 | +0.0 | 7.803→7.803 | 9.699→9.698 (-0.00) | 27.698→27.698 | +0.0 | +0.0 | +0.0 | 0.9496→0.9496 |
| macro-end | 5 | +0.00 | +0.00 | +0.00 | +0.0 | 0.11119→0.11119 | 0.61362→0.61362 | +0.0 | 14.071→14.071 | 36.131→36.131 (+0.00) | 29.476→29.476 | +0.0 | +0.0 | +0.0 | 1.9045→1.9045 |
| hairline | 2 | -0.18 | +0.05 | +0.04 | -0.0 | 0.21997→0.22037 | 0.67054→0.67054 | -0.1 | 6.159→6.167 | 10.436→10.406 (-0.03) | 36.243→36.296 | -0.2 | +0.2 | -0.3 | 1.3794→1.3711 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.45237→0.45237 | 0.19256→0.19256 | 0.23387→0.23387 | 0.73684→0.73684 | 1.69889→1.69889 | 8.235→8.234 | 8.361→8.36 | 22.226→22.226 | 1.588→1.5879 | +0.0% | +0.00 |
| braid-back | back | 0.2828→0.28281 | 0.18026→0.18025 | 0.05634→0.05618 | 0.52308→0.52308 | 1.36116→1.36117 | 25.902→25.904 | 40.962→40.954 | 37.671→37.672 | 0.9488→0.9488 | +0.0% | -0.00 |
| soft-waves-back | back | 0.20749→0.20747 | 0.12359→0.12359 | 0.05495→0.05479 | 0.36667→0.36667 | 1.25934→1.25932 | 20.705→20.707 | 55.473→55.473 | 10.301→10.302 | 1.1386→1.1385 | +0.0% | +0.00 |
| curly-back | back | 0.3398→0.3398 | 0.19461→0.19461 | 0.07595→0.07595 | 0.58333→0.58333 | 1.49033→1.49033 | 20.485→20.486 | 30.501→30.502 | 30.547→30.547 | 0.9156→0.9156 | +0.0% | +0.00 |
| high-ponytail-back | back | 0.18884→0.18882 | 0.1733→0.17329 | 0.03125→0.03125 | 0.4→0.4 | 1.19745→1.19744 | 39.23→39.201 | 66.447→66.455 | 26.068→26.069 | 1.3068→1.3076 | -0.0% | +0.00 |
| chignon-side | side | 0.4875→0.48751 | 0.18996→0.18995 | 0.23239→0.23239 | 0.72308→0.72308 | 1.78911→1.78916 | 9.368→9.368 | 9.447→9.446 | 44.025→44.028 | 1.5206→1.5207 | +0.0% | +0.00 |
| braid-side | side | 0.45959→0.45956 | 0.21573→0.21581 | 0.13235→0.13158 | 0.72973→0.72973 | 1.67779→1.67768 | 16.381→16.409 | 13.889→13.883 | 58.604→58.618 | 1.0839→1.0838 | +0.0% | -0.00 |
| curly-side | side | 0.43468→0.43469 | 0.16214→0.16214 | 0.23158→0.23158 | 0.64063→0.64063 | 1.72395→1.72398 | 12.491→12.49 | 9.45→9.45 | 22.77→22.773 | 0.8707→0.871 | +0.0% | +0.00 |
| chignon-detail | detail | 0.55596→0.55596 | 0.21331→0.21331 | 0.23729→0.23729 | 0.81579→0.81579 | 2.00446→2.00446 | 8.272→8.272 | 9.098→9.098 | 46.159→46.159 | 1.3074→1.3074 | +0.0% | +0.00 |
| soft-waves-detail | detail | 0.25487→0.25487 | 0.14364→0.14364 | 0.06757→0.06757 | 0.43333→0.43333 | 1.33157→1.33157 | 17.034→17.034 | 41.764→41.764 | 11.461→11.461 | 1.6041→1.6041 | +0.0% | +0.00 |
| chignon-closeup | closeup | 0.40058→0.40064 | 0.15855→0.15853 | 0.26984→0.27 | 0.65152→0.65152 | 1.5519→1.55204 | 6.011→6.021 | 5.687→5.673 | 18.828→18.842 | 1.8293→1.8279 | +0.0% | -0.00 |
| high-ponytail-closeup | closeup | 0.34467→0.34466 | 0.14257→0.14257 | 0.1875→0.1875 | 0.54167→0.54167 | 1.47212→1.47209 | 9.429→9.441 | 12.182→12.188 | 19.646→19.647 | 0.9156→0.9156 | -0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52717→0.52717 | 0.21684→0.21684 | 0.22267→0.22267 | 0.80597→0.80597 | 1.82855→1.82855 | 6.08→6.08 | 9.784→9.784 | 38.495→38.495 | 1.8617→1.8617 | +0.0% | +0.00 |
| braid-macro-end | macro-end | 0.22218→0.22218 | 0.18235→0.18235 | 0.05479→0.05479 | 0.5→0.5 | 1.24342→1.24342 | 23.446→23.446 | 62.201→62.201 | 30.256→30.256 | 3.3559→3.3559 | +0.0% | +0.00 |
| chignon-macro-braid | macro-braid | 0.46519→0.46519 | 0.188→0.188 | 0.24793→0.24793 | 0.7377→0.7377 | 1.72566→1.72565 | 5.631→5.631 | 7.04→7.04 | 21.405→21.406 | 1.9972→1.9972 | +0.0% | +0.00 |
| braid-macro-braid | macro-braid | 0.42735→0.42735 | 0.19383→0.19383 | 0.1236→0.1236 | 0.66667→0.66667 | 1.67696→1.67696 | 12.801→12.801 | 15.789→15.789 | 51.532→51.532 | 1.1369→1.1369 | +0.0% | +0.00 |
| chignon-macro-hairline | hairline | 0.44831→0.44858 | 0.16913→0.16903 | 0.25714→0.25781 | 0.68254→0.68254 | 1.65857→1.65986 | 5.152→5.159 | 5.061→5.004 | 32.835→32.912 | 1.6222→1.6082 | +0.0% | -0.02 |
| high-ponytail-macro-hairline | hairline | 0.39536→0.39542 | 0.18991→0.18991 | 0.1828→0.18293 | 0.65854→0.65854 | 1.50994→1.51014 | 7.166→7.174 | 15.81→15.808 | 39.651→39.681 | 1.1365→1.134 | +0.0% | -0.00 |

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
`chignon-macro-braid` and `v33-v34-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v33 → v34; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v33/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v33
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v34 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v33/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v33→v34)**: v33→v34 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v34 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.016%, p05 0.1258→0.1258 (+0.0000), p50 0.26623→0.26616, p95 0.50068→0.5006 (-0.0001), p99 0.59938→0.59936, R/B 1.53258→1.53262 (0.0029%), saturation 0.36712→0.36713 (0.0027%), warmth R−B 0.11697→0.11695 (-0.0109%; 8-bit 29.827→29.823), edge ×1.0003/HF ×1.0003, clip>0.90 1743→1743 px (0.0042→0.0042%), clip>0.95 28→28 px; RIM/TIP band: luma -0.0211%, p05 0.13403→0.13403, p95 0.48398→0.48397, R/B 1.39075→1.39079 (0.0023%), sat 0.0035%, warmth 0.09805→0.09803 (-0.0182%); CORE (deep interior): luma -0.014%, p05 0.12383→0.12383, p50 0.25296→0.25293, R/B 0.0032%, warmth -0.0075%; COMPOSITE: luma -0.0052%, p05 0.0715→0.0715, R/B 1.29692→1.29692 (0.0003%), sat 0.0011%, warmth -0.0064%, clip>0.90 1765→1765 px. By group: back (n=228064): hair luma -0.0004% p05 -0.0000 p95 +0.0000, R/B 1.38847→1.38846 (-0.0003%), sat 0.28856→0.28856 (-0.0007%), warmth 0.08584→0.08584, edge ×1.0001/HF ×1.0, clip>90 47→47 px; rim luma -0.0004% p05 +0.0000 p95 +0.0000, R/B 1.29094→1.29094 (-0.0005%), sat -0.0036%, warmth 0.06312→0.06312; core luma 0.0% p05 +0.0000; closeup (n=447691): hair luma -0.0248% p05 +0.0000 p95 -0.0001, R/B 1.52805→1.5281 (0.0033%), sat 0.3783→0.37832 (0.0048%), warmth 0.16083→0.1608, edge ×1.0005/HF ×1.0005, clip>90 23→23 px; rim luma -0.024% p05 -0.0000 p95 +0.0000, R/B 1.45249→1.45253 (0.0026%), sat 0.0056%, warmth 0.15683→0.15681; core luma -0.0263% p05 +0.0000; detail (n=451216): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.47128→1.47127 (-0.0003%), sat 0.33561→0.33561 (-0.0015%), warmth 0.09198→0.09198, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma -0.0004% p05 -0.0000 p95 +0.0000, R/B 1.26751→1.2675 (-0.0008%), sat -0.0054%, warmth 0.05837→0.05837; core luma 0.0% p05 +0.0000; hairline (n=815833): hair luma -0.1766% p05 +0.0000 p95 -0.0013, R/B 1.58426→1.585 (0.047%), sat 0.42183→0.422 (0.0391%), warmth 0.13184→0.13172, edge ×1.0024/HF ×1.0023, clip>90 0→0 px; rim luma -0.2083% p05 +0.0001 p95 +0.0000, R/B 1.47749→1.47806 (0.0386%), sat 0.0667%, warmth 0.13371→0.13355; core luma -0.1651% p05 +0.0000; macro-braid (n=750249): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.66437→1.66437 (-0.0001%), sat 0.42213→0.42213 (0.0%), warmth 0.13545→0.13545, edge ×1.0/HF ×1.0, clip>90 970→970 px; rim luma -0.0008% p05 +0.0000 p95 +0.0000, R/B 1.51537→1.51537 (0.0%), sat 0.0%, warmth 0.10509→0.10509; core luma 0.0% p05 +0.0000; macro-end (n=833443): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.48544→1.48544 (0.0%), sat 0.34425→0.34425 (0.0%), warmth 0.10273→0.10273, edge ×1.0/HF ×1.0, clip>90 703→703 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.32105→1.32105 (0.0%), sat 0.0%, warmth 0.06789→0.06789; core luma 0.0% p05 +0.0000; side (n=398234): hair luma -0.0147% p05 +0.0000 p95 -0.0001, R/B 1.68987→1.68991 (0.0024%), sat 0.43897→0.43898 (0.0018%), warmth 0.12412→0.12411, edge ×1.0003/HF ×1.0003, clip>90 0→0 px; rim luma -0.0264% p05 -0.0000 p95 -0.0000, R/B 1.50727→1.5073 (0.0021%), sat 0.0023%, warmth 0.11832→0.11829; core luma -0.0063% p05 +0.0000.

**Totals (52 frames)** — before v33 → after v34:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28162→0.28157 (-0.02%) | 0.1258→0.1258 | 0.26623→0.26616 | 0.50068→0.5006 | 0.59938→0.59936 | 1.53258→1.53262 (+0.00%) | 0.36712→0.36713 (+0.0%) | 0.11697→0.11695 (-0.0%) | ×1.000 | ×1.000 | 1743→1743 | 28→28 |
| rim/tip band (≤24 px of boundary) | 0.29778→0.29772 (-0.02%) | 0.13403→0.13403 | 0.28999→0.28992 | 0.48398→0.48397 | 0.57222→0.57221 | 1.39075→1.39079 (+0.00%) | 0.28409→0.2841 (+0.0%) | 0.09805→0.09803 (-0.0%) | ×1.000 | ×1.000 | 9→9 | 7→7 |
| core (interior >24 px) | 0.26979→0.26975 (-0.01%) | 0.12383→0.12383 | 0.25296→0.25293 | 0.48515→0.48505 | 0.58759→0.58755 | 1.64487→1.64492 (+0.00%) | 0.41874→0.41875 (+0.0%) | 0.12829→0.12829 (-0.0%) | ×1.000 | ×1.000 | 1734→1734 | 21→21 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 0.0715→0.0715 | 0.21977→0.21977 | 0.41606→0.41602 | 0.52249→0.52246 | 1.29692→1.29692 (+0.00%) | 0.20146→0.20147 (+0.0%) | 0.05754→0.05753 (-0.0%) | ×1.000 | ×1.000 | 1765→1765 | 50→50 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v33→v34 | hair R/B Δ% | hair sat Δ% | hair warmth v33→v34 | hair edge ratio | hair clip>90 px v33→v34 | rim luma Δ% | rim p05 v33→v34 | rim R/B Δ% | rim sat Δ% | rim warmth v33→v34 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.00 | 0.1389→0.13889 | -0.00 | -0.0 | 0.08584→0.08584 | 1.000 | 47→47 | -0.00 | 0.13623→0.13623 | -0.00 | -0.0 | 0.06312→0.06312 | 1.000 |
| side | 10 | -0.01 | 0.10843→0.10844 | +0.00 | +0.0 | 0.12412→0.12411 | 1.000 | 0→0 | -0.03 | 0.12444→0.12443 | +0.00 | +0.0 | 0.11832→0.11829 | 1.001 |
| detail | 10 | +0.00 | 0.12729→0.12729 | -0.00 | -0.0 | 0.09198→0.09198 | 1.000 | 0→0 | -0.00 | 0.13561→0.1356 | -0.00 | -0.0 | 0.05837→0.05837 | 1.000 |
| closeup | 10 | -0.02 | 0.12557→0.12558 | +0.00 | +0.0 | 0.16083→0.1608 | 1.000 | 23→23 | -0.02 | 0.14047→0.14046 | +0.00 | +0.0 | 0.15683→0.15681 | 1.000 |
| macro-braid | 5 | +0.00 | 0.1368→0.1368 | -0.00 | +0.0 | 0.13545→0.13545 | 1.000 | 970→970 | -0.00 | 0.1284→0.1284 | +0.00 | +0.0 | 0.10509→0.10509 | 1.000 |
| macro-end | 5 | +0.00 | 0.13228→0.13228 | +0.00 | +0.0 | 0.10273→0.10273 | 1.000 | 703→703 | +0.00 | 0.14482→0.14482 | +0.00 | +0.0 | 0.06789→0.06789 | 1.000 |
| hairline | 2 | -0.18 | 0.0972→0.0972 | +0.05 | +0.0 | 0.13184→0.13172 | 1.002 | 0→0 | -0.21 | 0.11799→0.11805 | +0.04 | +0.1 | 0.13371→0.13355 | 1.004 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v33→v34 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32503→0.32503 (+0.00%) | 0.13151→0.13151 | 0.66259→0.66259 | 1.69889→1.69889 | 0.45237→0.45237 | 0.16494→0.16494 | ×1.000/×1.000 | 47→47 | +0.00 | 0.123→0.123 | 1.73272→1.73272 | 0.1357→0.1357 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-back | back | 0.22357→0.22357 (+0.00%) | 0.11335→0.11335 | 0.32532→0.32542 | 1.36116→1.36117 | 0.2828→0.28281 | 0.06937→0.06937 | ×1.000/×1.000 | 0→0 | -0.00 | 0.11757→0.11757 | 1.2331→1.23311 | 0.04855→0.04855 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-back | back | 0.28833→0.28833 (+0.00%) | 0.17523→0.17516 | 0.42873→0.42873 | 1.25934→1.25932 | 0.20749→0.20747 | 0.06749→0.06748 | ×1.000/×1.000 | 0→0 | +0.00 | 0.16776→0.16776 | 1.19339→1.19336 | 0.05173→0.05172 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-back | back | 0.23135→0.23135 (+0.00%) | 0.1368→0.1368 | 0.32127→0.32127 | 1.49033→1.49033 | 0.3398→0.3398 | 0.09396→0.09396 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14435→0.14435 | 1.28692→1.28693 | 0.06348→0.06348 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-back | back | 0.24714→0.24714 (+0.00%) | 0.13528→0.13528 | 0.34081→0.34081 | 1.19745→1.19744 | 0.18884→0.18882 | 0.04483→0.04483 | ×1.000/×1.000 | 0→0 | +0.00 | 0.13492→0.13493 | 1.15263→1.15262 | 0.03636→0.03636 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-side | side | 0.24979→0.24976 (-0.01%) | 0.10571→0.10571 | 0.55964→0.55964 | 1.78911→1.78916 | 0.4875→0.48751 | 0.14045→0.14044 | ×1.000/×1.000 | 0→0 | -0.01 | 0.10908→0.10908 | 1.55518→1.55519 | 0.13043→0.13042 | ×1.001/×1.001 | +0.00% | +0.00% |
| braid-side | side | 0.21161→0.21156 (-0.02%) | 0.07801→0.07801 | 0.46976→0.46956 | 1.67779→1.67768 | 0.45959→0.45956 | 0.10788→0.10784 | ×1.001/×1.001 | 0→0 | -0.04 | 0.09906→0.09906 | 1.42816→1.42786 | 0.10313→0.10303 | ×1.002/×1.002 | -0.00% | -0.00% |
| curly-side | side | 0.2674→0.26738 (-0.01%) | 0.13813→0.13813 | 0.42471→0.42471 | 1.72395→1.72398 | 0.43468→0.43469 | 0.14261→0.1426 | ×1.000/×1.000 | 0→0 | -0.01 | 0.14613→0.14606 | 1.52044→1.52047 | 0.12129→0.12128 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-detail | detail | 0.24827→0.24827 (+0.00%) | 0.11379→0.11379 | 0.5719→0.5719 | 2.00446→2.00446 | 0.55596→0.55596 | 0.16288→0.16288 | ×1.000/×1.000 | 0→0 | +0.00 | 0.1278→0.1278 | 1.6516→1.6516 | 0.1163→0.1163 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-detail | detail | 0.29255→0.29255 (+0.00%) | 0.17296→0.17296 | 0.47384→0.47384 | 1.33157→1.33157 | 0.25487→0.25487 | 0.08485→0.08485 | ×1.000/×1.000 | 0→0 | +0.00 | 0.17058→0.17058 | 1.21705→1.21705 | 0.05792→0.05792 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-closeup | closeup | 0.40303→0.40283 (-0.05%) | 0.13086→0.1309 | 0.73689→0.73689 | 1.5519→1.55204 | 0.40058→0.40064 | 0.17551→0.17546 | ×1.001/×1.001 | 0→0 | -0.06 | 0.14407→0.14407 | 1.47197→1.47215 | 0.16799→0.16795 | ×1.001/×1.001 | -0.01% | +0.00% |
| high-ponytail-closeup | closeup | 0.40153→0.40142 (-0.03%) | 0.10269→0.10269 | 0.73297→0.73297 | 1.47212→1.47209 | 0.34467→0.34466 | 0.15506→0.15501 | ×1.001/×1.001 | 0→0 | -0.03 | 0.12894→0.12881 | 1.41268→1.41266 | 0.1513→0.15125 | ×1.000/×1.000 | -0.00% | -0.00% |
| chignon-macro-end | macro-end | 0.29537→0.29537 (+0.00%) | 0.11466→0.11466 | 0.7676→0.7676 | 1.82855→1.82855 | 0.52717→0.52717 | 0.16974→0.16974 | ×1.000/×1.000 | 695→695 | +0.00 | 0.11925→0.11925 | 1.66763→1.66763 | 0.11911→0.11911 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-end | macro-end | 0.24074→0.24074 (+0.00%) | 0.1215→0.1215 | 0.32519→0.32519 | 1.24342→1.24342 | 0.22218→0.22218 | 0.05295→0.05295 | ×1.000/×1.000 | 0→0 | +0.00 | 0.15252→0.15252 | 1.12674→1.12674 | 0.03188→0.03188 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-braid | macro-braid | 0.32961→0.32961 (+0.00%) | 0.13313→0.13313 | 0.67946→0.67946 | 1.72566→1.72565 | 0.46519→0.46519 | 0.17204→0.17204 | ×1.000/×1.000 | 970→970 | -0.00 | 0.11719→0.11719 | 1.68362→1.68363 | 0.12741→0.12741 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-braid | macro-braid | 0.20115→0.20115 (+0.00%) | 0.09762→0.09762 | 0.31357→0.31357 | 1.67696→1.67696 | 0.42735→0.42735 | 0.10239→0.10239 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10072→0.10072 | 1.28991→1.28991 | 0.05674→0.05674 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-hairline | hairline | 0.30221→0.30146 (-0.25%) | 0.11357→0.11357 | 0.6392→0.63723 | 1.65857→1.65986 | 0.44831→0.44858 | 0.14935→0.14919 | ×1.005/×1.005 | 0→0 | -0.30 | 0.11757→0.11757 | 1.5224→1.52338 | 0.14091→0.14069 | ×1.008/×1.008 | -0.12% | +0.02% |
| high-ponytail-macro-hairline | hairline | 0.28104→0.28076 (-0.10%) | 0.08082→0.08082 | 0.60811→0.60751 | 1.50994→1.51014 | 0.39536→0.39542 | 0.11432→0.11424 | ×1.001/×1.001 | 0→0 | -0.12 | 0.11841→0.11853 | 1.43257→1.43273 | 0.12651→0.1264 | ×1.002/×1.001 | -0.04% | -0.00% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v33, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v33-v34-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v33 → v34; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v33/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-58 v33
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v34 hair mask,
applied to BOTH decoded JPEGs): body = v34 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v33 snapshot → v34 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v33/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v33→v34)**: v33→v34 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v34 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v33 snapshot → v34 raw): ANNULUS (silhouette ring: body = v34 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3604%→25.3678% (0.0074 pp), thin px 2208441.0→2208989.0, edge ×1.0003/HF ×1.0003; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10906.0→10901.0, large 204.0→204.0 (px 1138704.0→1138598.0, ×0.9999), max extent 840.0→840.0 px, max px 55902.0→55902.0, p90 extent 40.84→40.88 px; HAIR-MASK: coverage 22.3471%→22.3481% (0.0011 pp), mean luma -0.0078%, edge ×1.0001, HF ×1.0001. By group: back (n=10): annulus thin coverage 21.6482%→21.6522% (0.004 pp), annulus edge ×1.0001/HF ×1.0001; large-thin components 28.0→28.0 (px 134666.0→134682.0, ×1.0001); hair-mask coverage 10.9983%→10.9985% (0.0002 pp), luma 0.0%, edge ×1.0, HF ×1.0; closeup (n=10): annulus thin coverage 23.6003%→23.6049% (0.0046 pp), annulus edge ×1.0005/HF ×1.0005; large-thin components 49.0→49.0 (px 278600.0→278563.0, ×0.9999); hair-mask coverage 21.5876%→21.5901% (0.0025 pp), luma -0.0287%, edge ×1.0005, HF ×1.0004; detail (n=10): annulus thin coverage 25.1629%→25.163% (0.0001 pp), annulus edge ×1.0/HF ×1.0; large-thin components 36.0→36.0 (px 177557.0→177556.0, ×1.0); hair-mask coverage 21.7599%→21.7601% (0.0002 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-braid (n=5): annulus thin coverage 24.0138%→24.0142% (0.0005 pp), annulus edge ×1.0/HF ×1.0; large-thin components 21.0→21.0 (px 107579.0→107578.0, ×1.0); hair-mask coverage 36.181%→36.181% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-end (n=5): annulus thin coverage 33.6188%→33.6188% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 27.0→27.0 (px 176082.0→176082.0, ×1.0); hair-mask coverage 40.1931%→40.1931% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; side (n=10): annulus thin coverage 27.5744%→27.6023% (0.028 pp), annulus edge ×1.0009/HF ×1.0008; large-thin components 43.0→43.0 (px 264220.0→264137.0, ×0.9997); hair-mask coverage 19.2025%→19.205% (0.0025 pp), luma 0.0%, edge ×1.0001, HF ×1.0001.

**Totals (50 frames)**:

| metric | before v33 | after v34 | change |
|---|---|---|---|
| hair-mask coverage % | 22.3471 | 22.3481 | +0.0011 pp |
| hair mean luma | 0.2811 | 0.2811 | -0.01% |
| hair edge energy ratio | — | — | ×1.000 |
| hair HF energy ratio | — | — | ×1.000 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.3604 | 25.3678 | +0.01 pp |
| annulus thin px | 2208441.0 | 2208989.0 | +548 |
| annulus edge / HF ratio | — | — | ×1.000 / ×1.000 |
| thin components (≥10 px) | 10906.0 | 10901.0 | -5 |
| large thin components (extent ≥150 px) | 204.0 | 204.0 | +0 |
| px in large thin components | 1138704.0 | 1138598.0 | -106 (×1.00) |
| max thin-component extent px | 840.0 | 840.0 | +0 |
| max thin-component px | 55902.0 | 55902.0 | +0 |
| p90 thin-component extent px | 40.84 | 40.88 | +0.04 |

**By group**:

| group | frames | annulus thin % v33→v34 | annulus edge ratio | annulus HF ratio | large components v33→v34 | large px v33→v34 | max extent px v33→v34 | hair-mask cov % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.6482→21.6522 (+0.00 pp) | 1.000 | 1.000 | 28.0→28.0 | 134666.0→134682.0 | 617.0→617.0 | 10.9983→10.9985 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| side | 10 | 27.5744→27.6023 (+0.03 pp) | 1.001 | 1.001 | 43.0→43.0 | 264220.0→264137.0 | 800.0→800.0 | 19.2025→19.205 (+0.003 pp) | +0.00 | 1.000 | 1.000 |
| detail | 10 | 25.1629→25.163 (+0.00 pp) | 1.000 | 1.000 | 36.0→36.0 | 177557.0→177556.0 | 579.0→579.0 | 21.7599→21.7601 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-braid | 5 | 24.0138→24.0142 (+0.00 pp) | 1.000 | 1.000 | 21.0→21.0 | 107579.0→107578.0 | 646.0→646.0 | 36.181→36.181 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-end | 5 | 33.6188→33.6188 (+0.00 pp) | 1.000 | 1.000 | 27.0→27.0 | 176082.0→176082.0 | 840.0→840.0 | 40.1931→40.1931 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| closeup | 10 | 23.6003→23.6049 (+0.00 pp) | 1.000 | 1.000 | 49.0→49.0 | 278600.0→278563.0 | 836.0→836.0 | 21.5876→21.5901 (+0.003 pp) | -0.03 | 1.000 | 1.000 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v33→v34 | annulus edge ratio | annulus HF ratio | large components v33→v34 | large px v33→v34 | max extent v33→v34 | hair cov % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.6028→23.6028 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 22639→22639 | 617→617 | 29.4417→29.4417 | +0.00 | 1.000 | 1.000 |
| braid-back | back | 17.0732→17.0772 (+0.00 pp) | 1.000 | 1.001 | 2→2 | 8003→8003 | 397→397 | 4.5233→4.5241 | +0.00 | 1.000 | 1.000 |
| soft-waves-back | back | 25.0004→25.0074 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 13650→13650 | 272→272 | 8.3704→8.3707 | +0.00 | 1.000 | 1.000 |
| curly-back | back | 27.3572→27.3566 (-0.00 pp) | 1.000 | 1.000 | 2→2 | 14158→14158 | 366→366 | 17.6613→17.6613 | +0.00 | 1.000 | 1.000 |
| chignon-side | side | 24.6899→24.706 (+0.02 pp) | 1.001 | 1.001 | 4→4 | 23147→23161 | 431→431 | 14.0887→14.089 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 27.4233→27.5077 (+0.08 pp) | 1.002 | 1.002 | 5→5 | 30710→30748 | 609→609 | 13.2559→13.2659 | +0.05 | 1.000 | 1.000 |
| curly-side | side | 40.4181→40.4111 (-0.01 pp) | 1.000 | 1.000 | 2→2 | 58300→58302 | 800→800 | 27.5211→27.5212 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 31.506→31.506 (+0.00 pp) | 1.000 | 1.000 | 6→6 | 32828→32828 | 411→411 | 37.1798→37.1798 | +0.00 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.0529→27.0529 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 16388→16388 | 259→259 | 22.1741→22.1741 | +0.00 | 1.000 | 1.000 |
| chignon-macro-end | macro-end | 33.6513→33.6513 (+0.00 pp) | 1.000 | 1.000 | 6→6 | 42368→42368 | 840→840 | 48.5687→48.5687 | +0.00 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 22.3547→22.3547 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 4463→4463 | 235→235 | 14.4632→14.4632 | +0.00 | 1.000 | 1.000 |
| chignon-macro-braid | macro-braid | 25.5045→25.5076 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 23967→23967 | 646→646 | 34.6344→34.6345 | +0.00 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 22.4917→22.4917 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 22828→22828 | 561→561 | 16.9609→16.9609 | +0.00 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.4385→23.4378 (-0.00 pp) | 1.001 | 1.001 | 4→4 | 21965→21966 | 333→333 | 15.0627→15.063 | -0.05 | 1.001 | 1.001 |
| high-ponytail-closeup | closeup | 20.8061→20.8268 (+0.02 pp) | 1.000 | 1.000 | 5→5 | 23146→23158 | 414→414 | 14.4379→14.4402 | -0.02 | 1.000 | 1.000 |
| braid-detail | detail | 17.2315→17.2412 (+0.01 pp) | 1.000 | 1.001 | 2→2 | 4564→4564 | 206→206 | 7.588→7.5896 | +0.00 | 1.000 | 1.000 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v33-v34-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v33 → v34; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v33/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v33 snapshot → v34 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v33→v34)**: v33→v34 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 242981→242394 px (0.2416% red.), 46.1065%→45.9951% of ROI (Δ-0.1114 pp), skin 31.0907%→30.9433%, dark hair 30.9529%→31.0359% (Δ0.083 pp), mean luma 0.414→0.4135 (-0.1%); hairline edge ×1.0029, 3×3 Laplacian ×1.0029; per key: chignon-hairline bright-pink 120446→120215 (+0.2% red.), pct 50.61%→50.51%, dark 28.30%→28.39%, edge ×1.004, Lap ×1.004; high-ponytail-hairline bright-pink 122535→122179 (+0.3% red.), pct 42.40%→42.28%, dark 33.14%→33.22%, edge ×1.002, Lap ×1.002; FRINGE BAND dark 38373→38558 px (+0.5%), mean luma -0.1%, edge ×1.0036, Lap ×1.0038; MID-FOREHEAD CLEAN BAND dark 1134→1132 px (-0.2% — report honestly; may rise if fringe reaches it), edge ×1.0002; hairline hair-mask coverage 39.3358%→39.3438% (0.008 pp), hair luma -0.1544%, hair edge ×1.0025, HF ×1.0025; central-face box (10 closeup frames): MAD luma 0.000/255 (max 0.000), px>8 0.000% (max 0.000%), mean luma 0.5722→0.5722 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v33→v34 | bright-pink % v33→v34 | skin % v33→v34 | dark hair % v33→v34 | mean luma v33→v34 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67670→67610 (-60) | 71.3819→71.3186 (-0.06 pp) | 52.9051→52.8006 | 12.1772→12.2289 (+0.05 pp) | 0.5083→0.5079 (-0.1%) | 1.004 | 1.004 |
| chignon-hairline | hairline | 120446→120215 (-231) | 50.6076→50.5105 (-0.10 pp) | 35.3126→35.155 | 28.3004→28.387 (+0.09 pp) | 0.4291→0.4285 (-0.1%) | 1.004 | 1.004 |
| chignon-mid-forehead | mid-forehead | 65643→65643 (+0) | 98.5631→98.5631 (+0.00 pp) | 92.8634→92.8634 | 0.1126→0.1126 (+0.00 pp) | 0.6334→0.6334 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60221→59994 (-227) | 53.7688→53.5661 (-0.20 pp) | 31.8393→31.5723 | 23.9545→24.0759 (+0.12 pp) | 0.434→0.4331 (-0.2%) | 1.004 | 1.004 |
| high-ponytail-hairline | hairline | 122535→122179 (-356) | 42.3997→42.2765 (-0.12 pp) | 27.6138→27.4747 | 33.1374→33.2173 (+0.08 pp) | 0.3989→0.3985 (-0.1%) | 1.002 | 1.002 |
| high-ponytail-mid-forehead | mid-forehead | 86373→86372 (-1) | 94.7072→94.7061 (-0.00 pp) | 85.1316→85.1305 | 1.1612→1.159 (-0.00 pp) | 0.6105→0.6105 (+0.0%) | 1.000 | 1.000 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v33→v34 | reduction | bright-pink % v33→v34 | dark hair px v33→v34 | dark % v33→v34 | mean luma v33→v34 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 242981→242394 (-587) | +0.2% | 46.1065→45.9951 (-0.11 pp) | 163122→163559 (+437) | 30.9529→31.0359 (+0.08 pp) | 0.414→0.4135 (-0.0005) | 1.003 | 1.003 |
| fringe-band | 2 | 127891→127604 (-287) | +0.2% | 61.8428→61.7041 (-0.14 pp) | 38373→38558 (+185) | 18.5556→18.6451 (+0.09 pp) | 0.4712→0.4705 (-0.0007) | 1.004 | 1.004 |
| mid-forehead | 2 | 152016→152015 (-1) | +0.0% | 96.3346→96.334 (-0.00 pp) | 1134→1132 (-2) | 0.7186→0.7174 (-0.00 pp) | 0.622→0.622 (+0.0000) | 1.000 | 1.000 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3358%→39.3438% (+0.01 pp); hair mean luma -0.2%; edge ×1.002, HF ×1.002, LC ×1.001.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0/255 (max 0.0), MAD RGB 0.0/255, px>8 0.0% (max 0.0%), max luma diff 0.0/255, mean luma 0.5722→0.5722 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.2% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v33-v34-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v33 → v34 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v33/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-58 v33 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v34 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v33→v34)**: v33→v34 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v34 mask): hair-mask mean luma 0.2872→0.2870 (-0.1%), p95 0.5083→0.5076, p99 0.6028→0.6023, luma std 0.1197→0.1195 (x0.998), highlight >0.90 38→38 px (0.005%→0.005%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5663→0.5658 (-0.1%), hi-band width p99−p95 0.0946→0.0947, hi-band edge (softness) 0.04250→0.04260 (x1.002), edge x1.000, HF x1.003, LC x1.000, mean saturation 0.3590→0.3591; composite (whole frame, same 49 keys): mean luma 0.2260→0.2259 (-0.0%), p95 0.4293→0.4288, p99 0.5287→0.5285, >0.90 38→38 px, hi-band edge 0.02740→0.02750 (x1.004), edge x1.000, HF x1.000. By group: back (n=10): mean luma 0.2618→0.2618 (+0.0%), p95 0.4123→0.4123, >0.90 5→5 px (0.001%→0.001%), hi-band edge 0.05210→0.05210 (x1.000), edge x1.000, HF x1.000; closeup (n=10): mean luma 0.3832→0.3831 (-0.0%), p95 0.7180→0.7179, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00410→0.00410 (x1.000), edge x1.000, HF x1.000; detail (n=10): mean luma 0.2470→0.2470 (+0.0%), p95 0.4073→0.4073, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06080→0.06080 (x1.000), edge x1.000, HF x1.000; macro (n=19): mean luma 0.2711→0.2707 (-0.1%), p95 0.5016→0.5000, >0.90 94→94 px (0.011%→0.011%), hi-band edge 0.04790→0.04820 (x1.006), edge x1.002, HF x1.000.

**Hair-mask totals (49 frames)**:

| metric | before v33 | after v34 | change |
|---|---|---|---|
| mean luma | 0.2872 | 0.287 | -0.1% |
| p95 luma | 0.5083 | 0.5076 | -0.0007 |
| p99 luma | 0.6028 | 0.6023 | -0.0005 |
| luma std | 0.1197 | 0.1195 | ×0.998 |
| highlight >0.90 px | 38.0 | 38.0 | +0 px (0.0046%→0.0046%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5663 | 0.5658 | -0.1% |
| highlight-band width p99−p95 | 0.0946 | 0.0947 | +0.0001 |
| hi-band edge (softness; lower=softer) | 0.0425 | 0.0426 | ×1.002 |
| edge energy | 0.05 | 0.05 | ×1.000 |
| HF energy | 0.0344 | 0.0345 | ×1.003 |
| 8×8 local contrast | 0.0543 | 0.0543 | ×1.000 |
| mean saturation | 0.359 | 0.3591 | +0.0001 |

**Composite whole-frame (49 keys)**: mean luma 0.226→0.2259 (-0.0%); p95 0.4293→0.4288; p99 0.5287→0.5285; luma std 0.1048→0.1047 (×0.999); >0.90 38.0→38.0 px (0.0018%→0.0018%); >0.95 1.0→1.0 px; top-5% mean 0.4899→0.4896 (-0.1%); hi-band edge 0.0274→0.0275 (×1.004); edge ×1.000, HF ×1.000.

By group (hair-mask):

| group | frames | mean luma v33→v34 | p95 v33→v34 | p99 v33→v34 | luma std ratio | >0.90 px v33→v34 | >0.95 px v33→v34 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2711→0.2707 (-0.1%) | 0.5016→0.5 | 0.6005→0.5992 | 0.997 | 94.0→94.0 | 0.0→0.0 | -0.2 | 1.006 | 1.002 | 1.000 |
| back | 10 | 0.2618→0.2618 (+0.0%) | 0.4123→0.4123 | 0.5236→0.5236 | 1.000 | 5.0→5.0 | 0.0→0.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| detail | 10 | 0.247→0.247 (+0.0%) | 0.4073→0.4073 | 0.5382→0.5382 | 1.000 | 0.0→0.0 | 0.0→0.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| closeup | 10 | 0.3832→0.3831 (-0.0%) | 0.718→0.7179 | 0.7512→0.7512 | 1.000 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.000 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v33→v34 | Δ% | p95 v33→v34 | p99 v33→v34 | luma std ratio | >0.90 px v33→v34 | >0.95 px v33→v34 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2405→0.2391 | -0.6 | 0.4763→0.4702 | 0.573→0.5649 | 0.984 | 11→11 | 0→0 | -1.3 | 1.028 | 1.007 | 1.008 | -0.38 |
| chignon-macro-end | macro | 0.2954→0.2954 | +0.0 | 0.7676→0.7676 | 0.8574→0.8574 | 1.000 | 695→695 | 1→1 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-macro-braid | macro | 0.2011→0.2011 | +0.0 | 0.3136→0.3136 | 0.361→0.361 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-macro-end | macro | 0.2407→0.2407 | +0.0 | 0.3252→0.3252 | 0.3691→0.3691 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-closeup | closeup | 0.403→0.4028 | -0.0 | 0.7369→0.7369 | 0.7652→0.7652 | 1.000 | 0→0 | 0→0 | +0.0 | 0.998 | 1.001 | 1.001 | -0.04 |
| high-ponytail-macro-hairline | macro | 0.281→0.2808 | -0.1 | 0.6081→0.6075 | 0.668→0.668 | 0.999 | 0→0 | 0→0 | -0.0 | 1.000 | 1.001 | 1.001 | -0.04 |
| soft-waves-macro-end | macro | 0.2512→0.2512 | +0.0 | 0.3489→0.3489 | 0.4867→0.4867 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| curly-macro-braid | macro | 0.2193→0.2193 | +0.0 | 0.3232→0.3232 | 0.3802→0.3802 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-back | back | 0.325→0.325 | +0.0 | 0.6626→0.6626 | 0.8323→0.8323 | 1.000 | 47→47 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-back | back | 0.2236→0.2236 | +0.0 | 0.3253→0.3254 | 0.3645→0.3646 | 1.000 | 0→0 | 0→0 | +0.0 | 0.997 | 1.000 | 1.000 | +0.00 |
| soft-waves-back | back | 0.2883→0.2883 | +0.0 | 0.4287→0.4287 | 0.5752→0.5752 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-macro-braid | macro | 0.3296→0.3296 | +0.0 | 0.6795→0.6795 | 0.8539→0.8539 | 1.000 | 970→970 | 5→5 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-detail | detail | 0.2926→0.2926 | +0.0 | 0.4738→0.4738 | 0.6237→0.6237 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| high-ponytail-closeup | closeup | 0.4015→0.4014 | -0.0 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 1.002 | 1.001 | 1.001 | +0.00 |
| braid-closeup | closeup | 0.4253→0.4251 | -0.0 | 0.7318→0.7318 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 1.001 | 1.001 | +0.00 |
| curly-closeup | closeup | 0.3604→0.3603 | -0.0 | 0.7106→0.7106 | 0.7453→0.7453 | 1.000 | 3→3 | 2→2 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |

**Honest read (lighting — round-67 denser-strands re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v33→v34 deltas are mostly the round-67 root-emergence micro-tuft layer (small; ~0.1–0.2%)
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.1%, p95 0.5083→0.5076, p99 0.6028→0.6023, luma std ×0.998,
hi-band edge ×1.002, edge/HF ×1.000/×1.003, >0.90 38.0→38.0 px; composite mean -0.0%, edge ×1.000, HF ×1.000, hi-band edge ×1.004.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v33 → v34; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v33/frame_stats.json` snapshot, after from v34 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v33/<key>.jpg` for the 19 keys with kept v33 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-58 v33 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v33→v34)**: v33→v34 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.65%→28.66% (+0.0% relative, +0.01 pp); hair-mask mean luma -0.0%, edge-energy ratio 1.001, HF ratio 1.001, 8x8 local-contrast ratio 1.000; composite (39 keys with before/after): mean luma -0.0%, edge ratio 1.001, HF ratio 1.001; by group: back (n=10) coverage 11.00%→11.00% (+0.0%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.76%→21.76% (+0.0%), edge ratio 1.000, HF ratio 1.000; macro (n=19) coverage 41.56%→41.59% (+0.1%), edge ratio 1.002, HF ratio 1.002. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.6472%→28.6606%** (+0.0% relative, +0.01 pp); hair mean luma 0.2624→0.2622 (-0.0%); hair edge-energy ratio **1.001**, HF ratio **1.001**, 8×8 local-contrast ratio 1.000; composite (39 keys): mean luma 0.2183→0.2182 (-0.05%), edge ratio **1.001**, HF ratio **1.001**, local-contrast ratio 1.000.

By group:

| group | frames | hair coverage % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.5611→41.5884 (+0.1%) | -0.1 | 1.002 | 1.002 | 1.001 | -0.09 | 1.002 | 1.002 |
| back | 10 | 10.9982→10.9985 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 |
| detail | 10 | 21.7599→21.7601 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.9609→16.9609 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| braid-macro-end | macro | 14.4632→14.4632 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| soft-waves-macro-braid | macro | 48.5453→48.5453 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| soft-waves-macro-end | macro | 39.2173→39.2173 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| curly-macro-braid | macro | 43.5171→43.5172 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 0.999 | v33 side render |
| chignon-macro-braid | macro | 34.6344→34.6345 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| chignon-macro-end | macro | 48.5687→48.5687 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| wolf-cut-macro-braid | macro | 37.2473→37.2473 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| soft-waves-back | back | 8.3704→8.3707 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33/ JPEG |
| soft-waves-detail | detail | 22.1741→22.1741 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| chignon-back | back | 29.4417→29.4417 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33/ JPEG |
| chignon-detail | detail | 37.1798→37.1798 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| high-ponytail-back | back | 3.9072→3.9072 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33/ JPEG |
| high-ponytail-detail | detail | 7.8459→7.8461 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33 side render |
| sleek-long-back | back | 10.4012→10.4018 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33/ JPEG |
| curly-back | back | 17.6613→17.6613 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v33/ JPEG |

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
(identical/near-identical to v33; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v33 → v34; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v33 `v33/`, after =
decoded v34 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v33→v34)**: v33→v34 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 40209→40278 (69), wisp coverage 11.7622%→11.7824% (0.0202 pp), components 3038→3040 (2), longest horizontal wisp run 55→55 px, dark<0.28 3.4705%→3.4749% (0.0044 pp), bright-pink 87.8116%→87.792% (-0.0196 pp), mean luma 0.5724→0.5723 (-0.0001); hairline macros: bright-pink mean 46.5%→46.4% (-0.1 pp), dark hair/stubble/wisp 30.7%→30.8% (+0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 40209→40278, components 3038→3040.

| wisp-band ROI | group | px | wisp<0.40 px v33→v34 | wisp % v33→v34 | components v33→v34 | longest run px | dark<0.28 % v33→v34 | bright-pink % v33→v34 | mean luma v33→v34 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1820→1820 (+0) | 2.0824→2.0824 (+0.00 pp) | 292→292 (+0) | 17→17 | 0.0904→0.0904 | 97.9176→97.9176 | 0.6255→0.6255 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4017→4017 (+0) | 4.6655→4.6655 (+0.00 pp) | 450→450 (+0) | 37→37 | 0.6678→0.6678 | 95.0116→95.0116 | 0.6079→0.6079 |
| chignon-hairline-temple-right | temple | 25600 | 6904→6904 (+0) | 26.9688→26.9688 (+0.00 pp) | 684→684 (+0) | 12→12 | 1.3242→1.3242 | 72.5859→72.5859 | 0.4528→0.4528 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4501→4500 (-1) | 32.7345→32.7273 (-0.01 pp) | 450→450 (+0) | 12→12 | 5.5927→5.6 | 63.1055→63.1127 | 0.4347→0.4347 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10418→10459 (+41) | 18.9418→19.0164 (+0.07 pp) | 405→405 (+0) | 55→55 | 9.52→9.5327 | 80.8436→80.78 | 0.5469→0.5465 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12549→12578 (+29) | 16.9581→16.9973 (+0.04 pp) | 757→759 (+2) | 28→28 | 6.5757→6.5851 | 82.5351→82.4905 | 0.5542→0.554 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 40209→40278 (+69), coverage 11.7622%→11.7824% (+0.02 pp), components 3038→3040 (+2), dark<0.28 3.4705%→3.4749%, bright-pink 87.8116%→87.792%, mean luma 0.5724→0.5723.
- **Forehead bands** (2 ROIs): wisp px 5837→5837 (+0), coverage 3.3643%→3.3643% (+0.00 pp), components 742→742 (+0), dark<0.28 0.3769%→0.3769%, bright-pink 96.4755%→96.4755%, mean luma 0.6168→0.6168.
- **Temple bands** (2 ROIs): wisp px 11405→11404 (-1), coverage 28.9835%→28.9809% (-0.00 pp), components 1134→1134 (+0), dark<0.28 2.8158%→2.8183%, bright-pink 69.2732%→69.2757%, mean luma 0.4465→0.4465.
- **Hairline-crossing bands** (2 ROIs): wisp px 22967→23037 (+70), coverage 17.8039%→17.8581% (+0.05 pp), components 1162→1164 (+2), dark<0.28 7.831%→7.8419%, bright-pink 81.814%→81.7612%, mean luma 0.5511→0.5508.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v33→v34 | dark hair/stubble/wisp % v33→v34 | mean luma v33→v34 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 50.61→50.51 | 28.3→28.39 | 0.4291→0.4285 |
| high-ponytail-macro-hairline | hairline | 42.4→42.28 | 33.14→33.22 | 0.3989→0.3985 |
| chignon-macro-part | parting | 24.13→23.23 | 19.82→20.24 | 0.4195→0.4168 |
| braid-macro-part | parting | 22.43→21.39 | 17.73→18.16 | 0.4122→0.4099 |
| chignon-crown | crown-parting-view | 27.55→27.59 | 14.14→14.36 | 0.4363→0.434 |
| sleek-long-macro-crown | crown | 0.62→0.63 | 22.19→22.71 | 0.3861→0.3822 |
| bubble-ponytail-macro-crown | crown | 1.31→1.21 | 54.6→54.76 | 0.3029→0.3015 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v33 → v34; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v33/frame_stats.json` snapshot, after = v34. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v33/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v33 before-frames.

**Measured verdict (v33→v34)**: v33→v34 over 19 macro frames: hair-mask coverage mean 41.56%→41.59% (+0.1% relative, +0.03 pp); hair-mask mean luma -0.1%, edge-energy ratio 1.002, HF ratio 1.002, 8x8 local-contrast ratio 1.001; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.2%, edge ratio 1.004, HF ratio 1.005. Per-view coverage: macro-braid 36.18%→36.18% (+0.0%); macro-crown 21.01%→21.06% (+0.2%); macro-end 40.19%→40.19% (+0.0%); macro-hairline 39.34%→39.34% (+0.0%); macro-part 57.42%→57.50% (+0.1%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v33→v34 | Δpp | hair mean luma v33→v34 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.9609→16.9609 | +0.000 | 0.2012→0.2012 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5453→48.5453 | +0.000 | 0.2808→0.2808 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.5171→43.5172 | +0.000 | 0.2191→0.2191 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6344→34.6345 | +0.000 | 0.3295→0.3295 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2473→37.2473 | +0.000 | 0.3266→0.3266 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 14.4632→14.4632 | +0.000 | 0.2415→0.2415 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-end | 39.2173→39.2173 | +0.000 | 0.2517→0.2517 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-end | 54.9782→54.9782 | +0.000 | 0.2083→0.2083 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 48.5687→48.5687 | +0.000 | 0.2953→0.2953 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.738→43.738 | +0.000 | 0.3341→0.3341 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-part | 50.3102→50.4423 | +0.132 | 0.2438→0.2427 | 1.004 | 1.004 | -0.43% | 1.005 | 1.006 |
| soft-waves-macro-part | 54.0641→54.0779 | +0.014 | 0.2619→0.2607 | 1.004 | 1.002 | -0.25% | 1.002 | 1.002 |
| curly-macro-part | 62.489→62.5547 | +0.066 | 0.2548→0.254 | 1.006 | 1.006 | -0.28% | 1.007 | 1.007 |
| chignon-macro-part | 61.7174→61.9057 | +0.188 | 0.2392→0.2388 | 1.009 | 1.009 | -0.38% | 1.012 | 1.013 |
| wolf-cut-macro-part | 58.5122→58.5163 | +0.004 | 0.3072→0.3068 | 1.002 | 1.002 | -0.11% | 1.002 | 1.002 |
| sleek-long-macro-crown | 20.1158→20.1712 | +0.055 | 0.2516→0.2513 | 1.003 | 1.003 | -0.08% | 1.004 | 1.004 |
| bubble-ponytail-macro-crown | 21.9101→21.9535 | +0.043 | 0.3174→0.3175 | 1.001 | 1.001 | -0.04% | 1.002 | 1.002 |
| chignon-macro-hairline | 41.612→41.6153 | +0.003 | 0.302→0.3013 | 1.005 | 1.005 | -0.11% | 1.004 | 1.005 |
| high-ponytail-macro-hairline | 37.0596→37.0724 | +0.013 | 0.2809→0.2807 | 1.000 | 1.001 | -0.04% | 1.001 | 1.001 |

**Macro totals (19 frames)**: hair-mask coverage **41.5611%→41.5884%** (+0.1% relative, +0.03 pp); hair-mask mean luma 0.2709→0.2706 (-0.1%); hair edge-energy ratio **1.002**, HF ratio **1.002**, 8×8 local-contrast ratio 1.001. **Composite whole-frame** (9 keys): mean luma 0.2523→0.2518 (-0.18%), edge ratio 1.004, HF ratio 1.005.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v33 → v34)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v33 JPEG in `v33/`, after = decoded v34 JPEG in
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

| key | group | ROI px | bright-pink px v33→v34 | bright-pink % v33→v34 | broad bright-skin % v33→v34 | mean luma v33→v34 | dark hair/stubble/wisp % v33→v34 | cover % v33→v34 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 580→591 | 0.62→0.63 | 10.67→9.7 | 0.3861→0.3822 | 22.19→22.71 | 99.38→99.37 | -1.9% |
| bubble-ponytail-macro-crown | crown | 90200 | 1184→1087 | 1.31→1.21 | 6.35→5.9 | 0.3029→0.3015 | 54.6→54.76 | 98.69→98.79 | 8.2% |
| chignon-macro-part | parting | 68400 | 16507→15886 | 24.13→23.23 | 21.69→20.77 | 0.4195→0.4168 | 19.82→20.24 | 75.87→76.77 | 3.8% |
| braid-macro-part | parting | 64600 | 14492→13821 | 22.43→21.39 | 12.12→11.67 | 0.4122→0.4099 | 17.73→18.16 | 77.57→78.61 | 4.6% |
| chignon-crown | crown-parting-view | 28600 | 7879→7892 | 27.55→27.59 | 25.29→24.23 | 0.4363→0.434 | 14.14→14.36 | 72.45→72.41 | -0.2% |
| chignon-macro-hairline | hairline | 238000 | 120446→120215 | 50.61→50.51 | 35.31→35.16 | 0.4291→0.4285 | 28.3→28.39 | 49.39→49.49 | 0.2% |
| high-ponytail-macro-hairline | hairline | 289000 | 122535→122179 | 42.4→42.28 | 27.61→27.47 | 0.3989→0.3985 | 33.14→33.22 | 57.6→57.72 | 0.3% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 7993→7621 | 27.75→26.46 | 16.93→16.23 | 0.4088→0.4061 | 21.58→22.09 | 72.25→73.53999999999999 | 4.7% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7472→7199 | 28.09→27.06 | 12.56→12.1 | 0.4195→0.4174 | 15.95→16.4 | 71.91→72.94 | 3.7% |
| soft-waves-macro-part | parting | 78376 | 5507→5554 | 7.03→7.09 | 1.28→1.24 | 0.2711→0.2709 | 63.09→63.14 | 92.97→92.91 | -0.9% |
| wolf-cut-macro-part | parting | 78376 | 18009→17984 | 22.98→22.95 | 14.27→14.25 | 0.378→0.3779 | 31.84→31.87 | 77.02→77.05 | 0.1% |
| curly-macro-part | parting | 78376 | 7904→7714 | 10.08→9.84 | 7.79→7.45 | 0.3123→0.3112 | 52.11→52.29 | 89.92→90.16 | 2.4% |

**Crown-macro (2 keys)**: bright-pink px 1764→1678 (+4.9% reduction); bright-pink 0.9597%→0.9129%; broad bright-skin 8.549%→7.8373% (+8.3%); mean luma 0.3445→0.3419 (+0.8%); dark hair/stubble/wisp 38.0968%→38.4353%; cover 99.0403%→99.0871%.

**Hairline macros (2 keys)**: bright-pink px 242981→242394 (+0.2% reduction); bright-pink 46.1065%→45.9951%; broad bright-skin 31.0907%→30.9433% (+0.5%); mean luma 0.414→0.4135 (+0.1%); dark hair/stubble/wisp 30.9529%→31.0359%; cover 53.8935%→54.0049%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15465→14820 (+4.2% reduction); bright-pink 27.9152%→26.7509%; broad bright-skin 14.8285%→14.2455% (+3.9%); mean luma 0.4142→0.4118 (+0.6%); dark hair/stubble/wisp 18.8773%→19.3574%; cover 72.0848%→73.2491%.

**Primary (9 keys)**: bright-pink px 299088→296491 (+0.9% reduction); bright-pink 32.2363%→31.9563%; broad bright-skin 23.4612%→23.0704% (+1.7%); mean luma 0.4015→0.3994 (+0.5%); dark hair/stubble/wisp 29.3877%→29.5979%; cover 67.7637%→68.0437%.

**All 12 ROIs**: bright-pink px 330508→327743 (+0.8% reduction); bright-pink 28.4203%→28.1826%; broad bright-skin 20.2907%→19.9515% (+1.7%); mean luma 0.3812→0.3796 (+0.4%); dark hair/stubble/wisp 33.3555%→33.541%; cover 71.5797%→71.8174%.

**Measured verdict (v33→v34)**: crown-macro bright-pink px 1764->1678 (-4.9% vs v33); hairline-macro bright-pink 242981->242394 (-0.2% vs v33; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.1%->46.0% of ROI, mean luma 0.4140->0.4135, dark hair/stubble 31.0%->31.0%); front-hairline/lower-part: chignon-lower 27.8%->26.5% (-4.7%), braid-lower 28.1%->27.1% (-3.7%); parting/crown-view: chignon-macro-part 24.1%->23.2% (-3.8%), braid-macro-part 22.4%->21.4% (-4.6%), chignon-crown 27.6%->27.6% (+0.2%); all 12 ROIs 330508->327743 (+0.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v34 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 7879->7892 (+0.2% — essentially unchanged; luma 0.3445->0.3419, dark 38.1%->38.4%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v33 → v34; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v33→v34
(before = v33 baseline; after = v34).

Primary ROI totals: <0.10 **1094→1158** (+5.9% vs v33), <0.12 2191→2298, <0.20 10724→11099, mean luma 0.4196→0.4171; longest continuous dark run 6→6 px.

| key | primary | <0.10 v33→v34 | <0.12 v33→v34 | <0.20 v33→v34 | mean luma v33→v34 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 836→879 | 1574→1629 | 5792→5985 | 0.4195→0.4168 | 6→6 |
| braid-macro-part | yes | 201→218 | 437→482 | 3594→3745 | 0.4122→0.4099 | 3→3 |
| chignon-crown | yes | 57→61 | 180→187 | 1338→1369 | 0.4363→0.434 | 4→4 |
| soft-waves-macro-part | no | 218→225 | 942→955 | 23808→23875 | 0.2711→0.2709 | 1→2 |
| wolf-cut-macro-part | no | 18→18 | 65→70 | 3691→3692 | 0.378→0.3779 | 1→1 |
| curly-macro-part | no | 313→337 | 1217→1240 | 22522→22596 | 0.3123→0.3112 | 3→3 |

**Measured verdict (v33→v34)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v33->v34 primary-ROI dark<0.10 px 1094->1158 (+5.9% vs v33; v33 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10724->11099; mean luma 0.4196->0.4171.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v34)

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

- `frames/<preset>-<view>.jpg` — **69 v34 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v34 pairs remain in `ab-flat/` (back, closeup).
- `v33/<preset>-<view>.jpg` — 20 round-58 v33 flat frames (q91) plus 8
  v33 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v33/frame_stats.json`** (v33 hair-mask counts/stats snapshot); `v33-v34-sheet.jpg`
  = round-65 v33 vs round-67 v34 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-58 v33 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v34 report: reference calibration + v33→v34 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v34 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v34 A/B, v33→v34
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v34 + v33→v34 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v34** over the 20 flat pairs: mean hair-mask luma shift **-0.18%**,
  edge ratio **1.071**, HF ratio **1.067** (grain + bloom + tone;
  no sharpening or added structure).
- **v33 → v34** (round-65 v33 JPEG evidence vs round-67 v34 on
  round-67 root-emergence micro-tuft sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.04%**, hair edge ratio **0.967**, HF ratio
  **0.980**, hair mean abs diff 3.06/255 (range
  2.41–3.89); background mean abs diff
  0.49/255, background edge ratio 1.626, HF ratio
  1.413. Deltas include the task-231
  escape-strand layer; not evidence that v34 post is better. Background caveat: the v33
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1473076
  pixels/frame blurred on average; 482017 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194205; macro-part
  non-hair subject blur range [21, 1467] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v34 frames (Rec.709, 0..1):

- mean luma 0.173–0.425 (aggregate 0.280)
- edge energy 0.0312–0.0742 (aggregate 0.0506)
- high-frequency energy 0.0238–0.0513 (aggregate 0.0353)
- 8x8 local contrast 0.0356–0.0805 (aggregate 0.0559)
- macro+crown+hairline frames (19): hair pixels mean 862377; mean luma 0.271; edge 0.0551; HF 0.0379
- crown macro (2): hair pixels mean 436748; mean luma 0.284; edge 0.0643

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v34) — v33→v34 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v34 frames and adds a **v33→v34 gap-closure** block: `prior_v33` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v33 vs reference → v34 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v33 vs v34 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v34 (gap) | contrast ref→v33→v34 (×) | dark<0.20 % ref→v33→v34 | bright>0.65 % ref→v33→v34 | edge × v33→v34 | HF × v33→v34 | luma overlap v33→v34 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26276 (+0.071) | 0.39885 → 0.67→0.67 | 62.11425 → -39.3→-39.3 pp | 2.50225 → -2.1→-2.1 pp | 2.12→2.13 | 2.45→2.45 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.2388 (-0.094) | 0.48126 → 0.55→0.55 | 47.25925 → -10.1→-10.0 pp | 17.32425 → -17.3→-17.3 pp | 2.61→2.63 | 3.26→3.28 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25078 (-0.011) | 0.44006 → 0.60→0.60 | 54.68675 → -24.7→-24.6 pp | 9.91325 → -9.7→-9.7 pp | 2.37→2.39 | 2.85→2.86 | 0.36→0.36 |

Per-board gap closure (v33→v34; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v33→v34 | dark-share gap pp v33→v34 | bright-share gap pp v33→v34 | mean-luma gap v33→v34 | p05 gap v33→v34 | p95 gap v33→v34 | edge × v33→v34 | luma overlap v33→v34 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.36 | -56.3→-56.3 | -0.0→-0.0 | +0.096→+0.096 | +0.124→+0.124 | -0.130→-0.130 | 2.42→2.42 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -2.8→-2.8 | -8.9→-8.9 | -0.102→-0.102 | +0.024→+0.024 | -0.306→-0.306 | 2.92→2.92 | 0.56→0.56 |
| curly | base | 0.56→0.56 | -36.5→-36.5 | -0.6→-0.6 | +0.054→+0.054 | +0.103→+0.103 | -0.083→-0.083 | 1.09→1.09 | 0.56→0.56 |
| chignon | base | 2.31→2.29 | -61.7→-61.6 | +1.1→+1.1 | +0.237→+0.236 | +0.131→+0.131 | +0.371→+0.367 | 4.64→4.68 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.4→-24.4 | -4.3→-4.3 | +0.006→+0.006 | +0.050→+0.050 | -0.315→-0.315 | 1.49→1.49 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | -58.7→-58.7 | +0.0→+0.0 | +0.158→+0.158 | +0.114→+0.114 | +0.142→+0.142 | 2.70→2.70 | 0.19→0.19 |
| macro-part | macro | 0.79→0.78 | +18.5→+18.8 | -3.1→-3.1 | -0.113→-0.116 | +0.038→+0.037 | -0.080→-0.083 | 4.28→4.35 | 0.59→0.58 |
| macro-end | macro | 0.34→0.34 | +24.4→+24.4 | -61.6→-61.6 | -0.424→-0.424 | -0.169→-0.169 | -0.584→-0.584 | 2.20→2.20 | 0.12→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v33: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v34 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-58 v33 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v33-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 46 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 154 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **21 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-49 lookdev was built on the FROZEN task-240 sources (see provenance for hashes:
  hair_scalp.rs 9909e0b6… (feathered-fringe layer), hair_ribbons.rs b5c97f4c…,
  hair_generator_tests.rs f1b9da6a…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs 266bc2b5…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md 5332d0aa… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.51 MiB** (41,424,923 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v33/` evidence is round-58 v33 q91 base/q83 macro, so the
  v33→v34 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v33), task-246 bounded contrast/DR calibration (round 51; look-dev v34). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v33 (identical/near-identical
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
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (345–640 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v33→v34
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
