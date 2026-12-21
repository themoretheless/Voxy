# Reference calibration + v20→v21 gap closure — look-dev v21 (round 54, task-255 hairline/halo white-wisp fix)

**Status: first objective reference comparison + a descriptive v20→v21 gap-closure update — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**

Round 54 rebuilds the 69 frames on the frozen task-255 sources — **hairline/halo white-wisp fix in the hair shader** (thin/fringe/baby/escape/halo strands keep brown translucent pigment; the grey class is retained in the main mass; shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — adds the new `hairline_tone_diagnostics` (white-wisp proxy: luma>0.50 & sat<0.25 / strict 0.55/0.22 in hairline ROI, fringe band, flyaway annulus, escape rim, main core; main-body grey proxy), and re-applies the same reference calibration (8 boards, fixed manual ROIs, same-scale stats, ratio-of-means) with v20→v21 gap closure to the v21 frames.

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gap closure is **descriptive only**: a statistic moving toward the reference is not evidence of perceptual improvement or photorealism, and a statistic staying below the reference is not a quality score. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v21 studio post, JPEG q91/q83). Prior v20 = the round-51 v20 before-frames (`v20/<render_key>.jpg` for the 3 shipped keys; otherwise the committed round-51 v20 frame, same q91/q83; `prior_v20.path`).

| board | kind | style | reference photo | render frame |
|---|---|---|---|---|
| board-braid.jpg | base | braid | `references/braid-kelvin-garba-31473242.jpg` — *Elegant Braided Hairstyle with Bead Adornments* (Kelvin Garba) | `frames/braid-detail.jpg` |
| board-soft-waves.jpg | base | soft-waves | `references/waves-alexander-mass-31052908.jpg` — *Elegant Blonde Hair in Modern Indoor Setting* (Alexander Mass) | `frames/soft-waves-detail.jpg` |
| board-curly.jpg | base | curly | `references/curly-pietro-henricky-34244334.jpg` — *Stylish Portrait of a Woman with Curly Hair* (Pietro Henricky) | `frames/curly-closeup.jpg` |
| board-chignon.jpg | base | chignon | `references/updo-abubakar-mamman-38552575.jpg` — *Top View of a Woman with a Natural Chignon* (abubakar mamman) | `frames/chignon-crown.jpg` |
| board-macro-braid.jpg | macro | macro-braid | `references/braid-burak-evlivan-29858713.jpg` — *Elegant Bridal Hairstyle with Pearl Accessories* (Burak Evlivan) | `frames/braid-macro-braid.jpg` |
| board-macro-curly.jpg | macro | macro-curly | `references/curls-eric-quinones-35721587.jpg` — *Close-up Portrait of Woman with Curly Hair* (Eric QUINONES) | `frames/curly-macro-braid.jpg` |
| board-macro-part.jpg | macro | macro-part | `references/part-vurzie-kim-15576674.jpg` — *A Young Woman Having Her Hair Braided* (Vurzie Kim) | `frames/chignon-macro-part.jpg` |
| board-macro-end.jpg | macro | macro-end | `references/waves-rdne-stock-project-6923472.jpg` — *Gros plan détaillé de la texture des cheveux blonds ondulés sur un fond clair (Close-up of wavy blonde hair texture on a light background)* (RDNE Stock project) | `frames/soft-waves-macro-end.jpg` |

All 8 pairings are **imperfect style references**, documented in the boards themselves (`mismatch_note` in metrics); e.g. base braid = box braids with beads in an updo vs a single low rope braid in a hair-only crop; base chignon = a near-black natural updo in shade vs our brown crown/parting macro. The reference photos include faces/backgrounds/models; the renders are a synthetic mannequin + procedural studio backdrop (or hair-only).

## 2. Fixed manual ROIs (unchanged from round 51; NOT segmentation)

For each board an explicit **manual hair-region box** was chosen a priori by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and were not tuned on the measured statistics.** They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box is the **right-side curly hair mass** on both reference and render (the wall-dominated left side was excluded in round 51 after an independent audit). The same ROIs are used for reference, v20 and v21 — the gap-closure comparison is on identical boxes.

| board | reference box (fractions) | reference box (px @ native) | render box (fractions) | render box (px @ 1920×1080) | reference ROI content (manual, not segmentation) |
|---|---|---|---|---|---|
| braid | 0.24,0.09,0.72,0.4 | 384,216–1152,960 (571,392 px) | 0.31,0.02,0.49,0.78 | 595,22–941,842 (283,720 px) | top braids + two shaved scalp-part lines (tight hair-dominant box; bokeh background and beaded ornament excluded) |
| soft-waves | 0.36,0.38,0.72,0.78 | 576,912–1152,1872 (552,960 px) | 0.27,0.02,0.51,0.78 | 518,22–979,842 (378,020 px) | long blonde wavy hair mass (tight hair-dominant box; right wall and dark sleeves excluded; some bright blonde highlights) |
| curly | 0.63,0.38,0.84,0.68 | 1008,912–1344,1632 (241,920 px) | 0.58,0.25,0.72,0.8 | 1114,270–1382,864 (159,192 px) | right-side curly hair mass beside the face (hair-dominant; the light-grey wall that dominates the left side is excluded) |
| chignon | 0.14,0.32,0.56,0.86 | 224,384–896,1032 (435,456 px) | 0.3,0.2,0.66,0.86 | 576,216–1267,929 (492,683 px) | left/central dark natural hair mass of the updo (hair-dominant; face/background excluded; near-black hair in shade) |
| macro-braid | 0.3,0.06,0.68,0.88 | 480,144–1088,2112 (1,196,544 px) | 0.29,0.02,0.56,0.96 | 557,22–1075,1037 (525,770 px) | braid shaft with pearl pins (tight hair-dominant box; pearls included; shoulder/skin minimised) |
| macro-curly | 0.02,0.12,0.26,0.78 | 32,192–416,1248 (405,504 px) | 0.25,0.05,0.7,0.92 | 480,54–1344,994 (812,160 px) | left-side dark curly hair mass beside the face (hair-dominant; wall excluded) |
| macro-part | 0.32,0.14,0.58,0.56 | 512,299–928,1194 (372,320 px) | 0.28,0.2,0.74,0.92 | 538,216–1421,994 (686,974 px) | parted/braided roots + hairline scalp/upper forehead between the hands (hair + scalp + forehead skin; fingers minimised) |
| macro-end | 0.68,0.26,0.98,0.95 | 1088,277–1568,1014 (353,760 px) | 0.04,0.0,0.82,0.42 | 77,0–1574,454 (679,638 px) | blonde wavy hair mass/ends (hair-dominant; some light background at top-left and bright low-saturation blonde highlights included) |

Render ROI descriptions: braid: hair-only braid: top hair mass + braid shaft (backdrop excluded by the tight box); soft-waves: hair-only soft-waves mass (backdrop excluded); curly: right-side curly hair mass beside the face (hair only); chignon: crown/whorl hair + parting scalp band (hair + scalp; small backdrop at corners); macro-braid: hair-only braid: top mass + braid shaft; macro-curly: curly hair mass (hair only); macro-part: crown/parting + pink scalp band + hair (hair + scalp; backdrop at corners); macro-end: dense soft-waves hair + upper ends (hair only; lower wispy backdrop excluded).

## 3. Same-scale statistics

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint) computed **v20 vs reference** and **v21 vs reference**. Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context; not segmentation) are also reported per board in metrics. The prior-v20 ROI stats use the same box on the v20 before frame.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post. **A brighter highlight / deeper shadow in v21 can raise clipping (>0.90/>0.95) or dark-share (<0.10) counts — clipping and black-crush are checked separately in `contrast_diagnostics` and the dark-stroke/scalp guards; the reference comparison alone cannot establish that contrast was added without loss of softness.**

## 4. Per-board results (hair ROI: reference / v20 / v21)

| board | mean luma ref→v20→v21 | p05 ref→v20→v21 | p50 ref→v20→v21 | p95 ref→v20→v21 | contrast ref→v20→v21 | R/B ref→v20→v21 | sat mean ref→v20→v21 | dark<0.20 % ref→v20→v21 | bright>0.65 % ref→v20→v21 | edge ref→v20→v21 | HF ref→v20→v21 | luma overlap v20→v21 vs ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→0.23756→0.23733 | 0.02772→0.15543→0.15424 | 0.10166→0.24169→0.24169 | 0.42471→0.29504→0.29439 | 0.39699→0.13962→0.14015 | 1.18807→1.27177→1.27605 | 0.25217→0.21465→0.2173 | 78.355→21.578→21.711 | 0.014→0.0→0.0 | 0.00477→0.01136→0.01136 | 0.00219→0.00771→0.0077 | 0.2789→0.2795 |
| soft-waves | 0.37939→0.27817→0.27749 | 0.14349→0.16971→0.16889 | 0.35236→0.27473→0.27444 | 0.73131→0.42372→0.42064 | 0.58782→0.25401→0.25175 | 1.63325→1.29→1.29879 | 0.44242→0.22475→0.22968 | 15.653→12.433→12.662 | 9.368→0.411→0.388 | 0.01076→0.03073→0.03066 | 0.00506→0.02131→0.02125 | 0.5613→0.5611 |
| curly | 0.20191→0.2619→0.26091 | 0.0414→0.14995→0.14849 | 0.16955→0.26083→0.25945 | 0.46904→0.40041→0.40011 | 0.42765→0.25046→0.25162 | 1.56315→1.5871→1.61084 | 0.37517→0.37478→0.38465 | 58.618→20.064→20.644 | 0.627→0.084→0.082 | 0.03478→0.03972→0.03967 | 0.0221→0.02718→0.02717 | 0.5555→0.559 |
| chignon | 0.04457→0.28446→0.28415 | 0.00392→0.139→0.13875 | 0.02745→0.2578→0.25737 | 0.18687→0.55898→0.55887 | 0.18295→0.41998→0.42013 | 1.30377→1.51716→1.52325 | 0.26715→0.3821→0.38512 | 95.831→32.123→32.34 | 0.0→1.118→1.112 | 0.01035→0.04822→0.04808 | 0.00661→0.03264→0.03256 | 0.1062→0.1061 |
| macro-braid | 0.19117→0.19822→0.19753 | 0.04062→0.09046→0.09031 | 0.12404→0.20249→0.20109 | 0.60979→0.29774→0.29715 | 0.56917→0.20727→0.20685 | 1.60007→1.47167→1.49012 | 0.37715→0.32018→0.32844 | 73.448→48.291→48.657 | 4.31→0.001→0.002 | 0.01462→0.0218→0.02173 | 0.00802→0.01503→0.015 | 0.5073→0.5095 |
| macro-curly | 0.06461→0.22596→0.22477 | 0.00587→0.12366→0.122 | 0.04896→0.22698→0.2258 | 0.17837→0.32373→0.32285 | 0.1725→0.20007→0.20085 | 1.83699→1.72835→1.76374 | 0.56986→0.43878→0.45134 | 96.59→35.595→36.312 | 0.0→0.015→0.013 | 0.01493→0.04031→0.04033 | 0.00933→0.02735→0.02736 | 0.1798→0.1829 |
| macro-part | 0.4046→0.29411→0.29388 | 0.08845→0.12982→0.12982 | 0.43674→0.25278→0.25226 | 0.63957→0.56006→0.56006 | 0.55112→0.43024→0.43024 | 1.58821→1.49107→1.4957 | 0.42436→0.38238→0.38483 | 17.506→34.319→34.43 | 3.251→0.229→0.227 | 0.01414→0.06037→0.06032 | 0.00715→0.04087→0.04083 | 0.5806→0.5813 |
| macro-end | 0.67118→0.24978→0.24889 | 0.30057→0.13411→0.13287 | 0.70524→0.25566→0.25505 | 0.93281→0.34778→0.3467 | 0.63225→0.21367→0.21382 | 1.33936→1.32757→1.34033 | 0.29029→0.26516→0.27276 | 1.493→23.562→23.968 | 61.736→0.034→0.031 | 0.02058→0.04332→0.04324 | 0.01049→0.02946→0.0294 | 0.1202→0.1196 |

## 5. Gap closure — v20→v21 toward the reference (per board)

Each cell is **v20 → v21**; contrast ratio = render contrast / reference contrast; gaps = render − reference; edge/HF = render / reference (same ROI, same reference).

| board | contrast ratio | contrast gap | mean-luma gap | p05 gap | p95 gap | dark<0.20 gap pp | bright>0.65 gap pp | sat ratio | R/B ratio | edge × | HF × | luma overlap (vs ref) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.35-0.35 | -0.257--0.257 | +0.097-+0.097 | +0.128-+0.127 | -0.130--0.130 | -56.8--56.6 | -0.0--0.0 | 0.85-0.86 | 1.07-1.07 | 2.38-2.38 | 3.52-3.52 | 0.28-0.28 |
| soft-waves | 0.43-0.43 | -0.334--0.336 | -0.101--0.102 | +0.026-+0.025 | -0.308--0.311 | -3.2--3.0 | -9.0--9.0 | 0.51-0.52 | 0.79-0.80 | 2.86-2.85 | 4.21-4.20 | 0.56-0.56 |
| curly | 0.59-0.59 | -0.177--0.176 | +0.060-+0.059 | +0.109-+0.107 | -0.069--0.069 | -38.6--38.0 | -0.5--0.5 | 1.00-1.03 | 1.02-1.03 | 1.14-1.14 | 1.23-1.23 | 0.56-0.56 |
| chignon | 2.30-2.30 | +0.237-+0.237 | +0.240-+0.240 | +0.135-+0.135 | +0.372-+0.372 | -63.7--63.5 | +1.1-+1.1 | 1.43-1.44 | 1.16-1.17 | 4.66-4.65 | 4.94-4.93 | 0.11-0.11 |
| macro-braid | 0.36-0.36 | -0.362--0.362 | +0.007-+0.006 | +0.050-+0.050 | -0.312--0.313 | -25.2--24.8 | -4.3--4.3 | 0.85-0.87 | 0.92-0.93 | 1.49-1.49 | 1.87-1.87 | 0.51-0.51 |
| macro-curly | 1.16-1.16 | +0.028-+0.028 | +0.161-+0.160 | +0.118-+0.116 | +0.145-+0.144 | -61.0--60.3 | +0.0-+0.0 | 0.77-0.79 | 0.94-0.96 | 2.70-2.70 | 2.93-2.93 | 0.18-0.18 |
| macro-part | 0.78-0.78 | -0.121--0.121 | -0.110--0.111 | +0.041-+0.041 | -0.080--0.080 | +16.8-+16.9 | -3.0--3.0 | 0.90-0.91 | 0.94-0.94 | 4.27-4.27 | 5.72-5.71 | 0.58-0.58 |
| macro-end | 0.34-0.34 | -0.419--0.418 | -0.421--0.422 | -0.166--0.168 | -0.585--0.586 | +22.1-+22.5 | -61.7--61.7 | 0.91-0.94 | 0.99-1.00 | 2.10-2.10 | 2.81-2.80 | 0.12-0.12 |

## 6. Group means & group gap closure (unweighted; group ratios = ratio of group means)

| group | n | mean luma ref→v21 | contrast ref→v20→v21 (×) | dark<0.20 % ref→v20→v21 | bright>0.65 % ref→v20→v21 | edge × v20→v21 | HF × v20→v21 | luma overlap v20→v21 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26497 | 0.39885 → 0.67→0.67 | 62.11425 → -40.6→-40.3 pp | 2.50225 → -2.1→-2.1 pp | 2.14→2.14 | 2.47→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24127 | 0.48126 → 0.55→0.55 | 47.25925 → -11.8→-11.4 pp | 17.32425 → -17.3→-17.3 pp | 2.58→2.58 | 3.22→3.22 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25312 | 0.44006 → 0.60→0.60 | 54.68675 → -26.2→-25.8 pp | 9.91325 → -9.7→-9.7 pp | 2.37→2.36 | 2.84→2.84 | 0.36→0.36 |

Group closure deltas (v21 − v20; positive contrast-ratio / dark-gap / bright-gap / overlap = movement toward the reference):

| group | Δ contrast ratio | Δ contrast gap | Δ mean-luma gap | Δ p05 gap | Δ p95 gap | Δ dark gap pp | Δ bright gap pp | Δ sat ratio | Δ R/B ratio | Δ edge ratio | Δ HF ratio | Δ luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | -0.000 | -0.000 | -0.001 | -0.001 | -0.001 | +0.29 | -0.01 | +0.015 | +0.007 | -0.004 | -0.004 | +0.001 |
| macro | +0.000 | +0.000 | -0.001 | -0.001 | -0.001 | +0.40 | -0.00 | +0.019 | +0.011 | -0.003 | -0.003 | +0.001 |
| all | +0.000 | +0.000 | -0.001 | -0.001 | -0.001 | +0.34 | -0.00 | +0.017 | +0.009 | -0.004 | -0.004 | +0.001 |

## 7. What changed, what matches, what still differs (descriptive only)

The task-255 hairline/halo white-wisp fix is **shader-only**: thin/fringe/baby/escape/halo strands keep brown translucent pigment while the grey class is retained in the main mass; it re-baselines contrast/highlights/saturation and all diagnostics against v20 and adds the new hairline/halo tone proxy. After v21:

- **Contrast**: v21 all-board hair-ROI contrast is **0.38646→0.38621** (-0.1%) across the 52-frame contrast set; in reference calibration the group contrast ratio moved **all ×0.60→×0.60** (base ×0.67→×0.67, macro ×0.55→×0.55). The reference contrast gap is therefore **partly closed but NOT closed** — v21 contrast is still below the reference level (ratio < 1; all ≈0.58).
- **Shadows / dark share**: hair-ROI dark<0.20 share went **29.155→29.492% (+0.34 pp)**, dark<0.10 **3.207→3.33% (+0.12 pp)**; the dark-share gap vs the references moved **all -26.2→-25.8 pp** (base -40.6→-40.3, macro -11.8→-11.4) — deeper shadows move toward the reference dark share but the render still has far fewer dark pixels than the references.
- **Highlights / bright share**: bright>0.65 share went **3.478→3.46% (-0.02 pp)**; the bright-share gap vs references moved **all -9.7→-9.7 pp** (base -2.1→-2.1, macro -17.3→-17.3). Bright highlights are still far below the references (the highlight lift was bounded: modest gain only).
- **Clipping / black crush / softness (round-54 result)**: round-52 history: first pass eeac85d7 hair-ROI clip>0.90 **23→77,584 px (0.318%)**, >0.95 **22→35,419 px**, composite 45→77,606, lighting 0→1,941 — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-ROI clip>0.90 23→3342 px (0.014% of hair-mask px), >0.95 22→36 px, composite >0.90 45→3364, lighting-diagnostic clip>0.90 →73.0 px** — targets ≤0.06% / ≤0.015% / ≤500 kept. dark-stroke primary `<0.10` **1012→1016** (≤1.25× v20 guard = 1265), longest run **6→7 px** — the dark zigzag does not return as a band. No material clipping indicated; banding is not expected from the smooth tonal terms but is NOT proven absent by these statistics; clipping/black-crush/softness are checked with the guards and by eye. **Parting/scalp: `wolf-cut-macro-part` UNCHANGED vs v20 (residual partial) — bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002 vs v20; +.0442 vs v18), skin_bright 21.30→21.30% — task-255 does not change the wolf band; its partial residual stays.** **Face**: central-face box MAD mean 0.0581/255 (max 0.29), px>8 mean 0.067% (max 0.4121%), max luma diff 82.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.
- **Sat / R-B**: hair saturation in the 52-frame set **+2.22%**, R/B **+1.08%**; reference saturation ratio all **×0.87→×0.89**, R/B ratio **×0.97→×0.98** — saturation moves slightly further below the references (×0.86→×0.83) as the contrast lift desaturates a little; warm/cool balance R/B stays close (×0.98→×0.95).
- **Edge/HF**: hair edge/HF in the 52-frame set **×0.997/×0.998**; reference edge ratio all **×2.37→×2.36**, HF **×2.84→×2.84** — renders have even higher edge/HF than before relative to the (often soft-focus/compressed) references; not a quality score.
- **Luma distributions**: ROI 32-bin luminance-histogram overlap (vs reference) **all 0.36→0.36** (base 0.38→0.38, macro 0.35→0.35); distributions moved modestly toward the references where contrast/highlights changed; overlap is still low-to-moderate (the boards remain loose style pairs).
- **What still differs / matched (summary)**: references remain much higher-contrast, brighter in highlights, with deeper blacks in the subject/hair regions and busier/lighter full-frame backgrounds (see full-frame tables in metrics); our render is still a low-key studio look-dev image. Warm-cool R/B remains close; saturation slightly lower; edge/HF higher. **The gap is reduced in contrast/dark/bright movement where the bounded calibration acted, but it is NOT closed, and no perceptual claim is made.**

### Hairline / halo tone diagnostics (v20→v21; white-wisp proxy + main-body grey proxy)

- **White-wisp proxy (luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22; fixed v21 hair mask both sides)**: **hairline_roi 3.517→3.3932%** (15947→15386 px), **fringe_band 2.1083→1.9144%**, **halo_annulus 0.9078→0.8702%**, **escape_rim 1.9771→1.9063%**, main_core 3.4374→3.3111% (control).
- **Main-body grey proxy (colour_diagnostics totals, 52 frames)**: low-sat share **23.158→22.12%**, saturation std 0.17592→0.17863, hue spread 15.06→14.659°, low-sat patchiness 0.8607→0.9081 — grey class retained in the main mass while hairline/halo whites drop.
- **Verdict (descriptive)**: hairline/halo tone v20→v21 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.52%→3.39% (-3.5179%; 15947→15386 px); fringe_band 2.11%→1.91% (-9.1954%; 3567→3239 px); halo_annulus 0.91%→0.87% (-4.1475%; 75058→71945 px); escape_rim 1.98%→1.91% (-3.5798%; 149115→143777 px); main_core 3.44%→3.31% (-3.6749%; 579556→558258 px). Main-body grey proxy: low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue spread 15.06→14.66°, low-sat patchiness 0.861→0.908. Descriptive proxy only (not a strand count); NOT a perceptual score.

### task-255 claim check (descriptive, independent v21 numbers)

- **Hairline/halo white-wisp**: hairline_roi 3.517→3.3932% (15947→15386 px; strict 1.1865→1.1413%), fringe_band 2.1083→1.9144%, halo_annulus 0.9078→0.8702%, escape_rim 1.9771→1.9063%, main_core 3.4374→3.3111% — did the hairline/halo whites drop without the main core rising?
- **Main-body grey retained**: low-sat share 23.158→22.12%, saturation std 0.17592→0.17863, hue spread 15.06→14.659° — grey class kept in the main mass (see hairline-tone section).
- **Bright / highlight gap**: bright>0.65 hair share 3.478→3.46% (-0.02 pp); bright-share gap vs references all -10→-10 pp (base -2.10→-2.11; macro -17.25→-17.26) and top-end p99 0.61328→0.61161. The bright gap moved only slightly; regardless of the movement it remains large (render highlights still far below the references).
- **Macro contrast gap**: macro contrast ratio ×0.546→×0.546; base ×0.667→×0.667; all ×0.601→×0.601. Macro contrast remains below the references (ratio < 1).
- **Wolf-cut scalp restore**: **Parting/scalp: `wolf-cut-macro-part` UNCHANGED vs v20 (residual partial) — bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002 vs v20; +.0442 vs v18), skin_bright 21.30→21.30% — task-255 does not change the wolf band; its partial residual stays.**
- **Saturation / grey proxy**: hair saturation mean +2.22% (v20→v21), R/B +1.08%; saturation ratio vs refs all ×0.868→×0.885 (base ×0.895→×0.910, macro ×0.846→×0.865) — moved toward 1, still below refs; low-sat share (grey proxy) 23.158→22.12% (Δ-1.04 pp), hue spread 15.06→14.659° — grey/low-sat variation retained (not washed out).
- **Clipping / plastic hotspots**: round-52 history: first pass eeac85d7 had hair-mask clip>0.90 23→77,584 px (0.318%), >0.95 35,419 px, lighting 0→1,941 px — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-mask clip>0.90 23→3342 px = 0.014% of hair-mask px (target ≤0.06%), >0.95 22→36 px (target ≤0.015%), composite >0.90 45→3364, lighting-diagnostic clip>0.90 →73.0 px (target ≤500), p99 0.61328→0.61161, bright>0.65 3.478→3.46% — clip remains low; no hotspot regression.**
- **Dark / black crush**: dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492%; dark-stroke primary 1012→1016 (≤1.25× v20 guard), run 6→7 px.
- **Softness / banding**: low-frequency saturation variance +5.96% vs high-frequency -0.79% (patchiness 1.1589→1.2346); edge/HF ×0.997/×0.998 — no low-frequency patch/banding signature in these statistics; banding is NOT proven absent by statistics (judge by eye); #4/#5/#7 remain Partial; 0/8; NOT photorealistic; #8 NOT met.

## 8. Limits — why this is NOT a calibrated match / no #8 credit

- **Different subject & hair**: different people (Pexels models vs a synthetic mannequin), different hair types/densities/colours/styles; the board pairings are loose style references, not matched shots (see `mismatch_note`). **Different capture**: pose, framing, lens, aperture, depth of field, focus plane, motion, lighting direction/colour/softness, HDRI/background, exposure, white balance. **Different processing**: web JPEG compression/resampling for references; 4× MSAA Metal render + our filmic/grain/bloom/vignette post + q91/q83 JPEG for renders. **No colour calibration**: no colour chart, no ICC/white-balance match, no reference-matched tone-mapping.
- **ROIs are manual targeted boxes, NOT segmentation / hair masks**: they include unavoidable non-hair material (scalp/forehead skin on part views; pearl pins; bright low-saturation blonde highlights; small background slivers) documented per box; they are a-priori and fixed, not tuned on the statistics (round-51 independent audit: curly neutral-bright 84.6%→0.4% after re-targeting; soft-waves 16.6%→5.3%; braid 6.9%→0.0%). They cover only the chosen region, not the whole hairstyle/head; a different box would give different numbers.
- **Only 8 boards**, one image pair each; the reference set mixes near-black hair in shade (chignon, macro-curly) with high-key blonde (macro-end), so group means are small-sample and outlier-sensitive (read per-board rows; e.g. base contrast ratio is an aggregate of very different boards).
- **Gap closure is descriptive, not causal or perceptual**: the shader-only contrast/DR calibration moves statistics, but the references differ in capture/lighting/lens/post/JPEG and content; a statistic moving toward the reference is not evidence of perceptual improvement, photorealism, or that the calibration is "correct". Clipping/black-crush/banding/softness must be judged with the contrast/dark-stroke/scalp/fringe/face/DOF guards and by eye; these statistics cannot certify absence of banding or preserved softness.
- **No perceptual validation**: no human ratings, no A/B preference, no calibrated reference matching; statistics cannot establish "photorealism" or a "reference match".

## 9. What would be required for a real #8 reference match

1. **Matched capture/grooming protocol**: same subject/hair (or a purpose-built reference set), same style/cut, same pose/framing, same camera/lens/DOF, same lighting rig (incl. HDRI/backdrop), same exposure/WB, colour chart + grey card, identical post-processing and JPEG settings; ideally raw references and same-resolution crops.
2. **Hair-only measurement**: hair masks/segmentation for both sides (or matched hair-only ROIs verified by masks), per-region stats (crown/part/ends/silhouette) rather than a few manual boxes; multiple references per style and per lighting condition.
3. **Calibrated colour**: ICC/colour-chart-based white balance and tone curves for both sides; report CIE Lab/ΔE, not only display-referred sRGB luma/R/B.
4. **Perceptual validation**: a blinded human study (pairwise preference / similarity ratings against references, calibrated rubric) and per-criterion perceptual scores — not just image statistics.
5. **Render-side fidelity**: physically based scattering/self-shadow, real lens/DOF, matched highlights so bright-share/contrast distributions can actually overlap; then re-run this comparison and show the gaps close.

## 10. Residuals / what this does not claim

- **#8 remains "Not met"**: first objective reference comparison + v20→v21 gap closure attempted (8 boards, fixed manual ROIs, objective stats, gaps/ratios, group means); still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- Round 54 changes only the hair shader (task-249 arc/end-targeted highlights + wolf-cut scalp-band restore + saturation nudge, bounded by the 3ff26bc8 highlight-rolloff hotfix after the eeac85d7 first pass was rejected for clipping; task-246 contrast/DR retained); geometry, light rig, post, gallery and reference boards/photos/ROIs are unchanged. The v20 before-frames are in `v20/` (+30 committed round-51 v20 frames for side/detail/macro-braid/macro-end before numbers; `v20-v21-sheet.jpg`, same q91/q83, JPEG-domain source-change, not a post A/B).
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The round-51 independent ROI choice (generator audit in `docs/hair-ribbons.md`) agrees on direction for the robust gaps; exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range still below references; saturation slightly lower; edge sharpness; light rig/DOF differences inside the "reference" statistics).

## 11. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev v21 re-render (task-255 sources; v20 before-frames already in v20/ + round-53 v20 extra keys via /tmp/v20-extra):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v20-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: contrast diagnostics, reference_calibration + gap closure, ROI boxes/counts/arithmetic, independent sips->BMP recompute, docs/rubric terms, determinism rerun
```

ROI boxes, per-board/group statistics and gap closure are in `metrics.json → reference_calibration` (`prior_v20`, `gap_closure`) and `metrics.json → contrast_diagnostics`; `summary.json` and `provenance.json` carry the compact closure + report/frame/reference hashes. Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and luminance-histogram overlap for representative boards from the shipped reference + v20/ + frames/ JPEGs via sips→BMP, recompute contrast-diagnostic hair-band stats + histogram overlap for `chignon-macro-hairline`, and guard counts, box arithmetic, gaps/ratios, group means, closure arithmetic and ranges.
