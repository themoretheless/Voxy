# Reference calibration + v19→v20 gap closure — look-dev v20 (round 53, task-252 containment + saturation calibration)

**Status: first objective reference comparison + a descriptive v19→v20 gap-closure update — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**

Round 53 rebuilds the 69 frames on the frozen task-252 sources — **wolf-cut/face brightening containment + saturation calibration in the hair shader** (shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-249 highlight-rolloff hotfix + task-246 bounded contrast/DR calibration retained) — and **re-applies the same reference calibration** (same 8 boards, same fixed manual hair-region ROIs, same-scale stats, ratio-of-means) to the v20 frames. Round 52 history is kept explicitly: the first arc/end-highlight pass (eeac85d7) was rejected for clipping (hair-mask clip>0.90 77,584 px = 0.318%; >0.95 35,419; lighting 1,941; p99 .641); hotfix 3ff26bc8 (rolloff knee .46/width .14) bound it (clip 3,222 px = 0.0132%, >.95 42, lighting 70, p99 .63176), with contrast .33936→.39610, bright 2.437→3.757%, gap all ×.5792→×.6155; wolf pink 23,274 but mean luma +.0590, skin_bright 24.05%; face max diff 83.3. Round 53 contains those residuals and raises saturation.

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gap closure is **descriptive only**: a statistic moving toward the reference is not evidence of perceptual improvement or photorealism, and a statistic staying below the reference is not a quality score. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v20 studio post, JPEG q91/q83). Prior v19 = the round-51 v19 before-frames (`v19/<render_key>.jpg` for the 3 shipped keys; otherwise the committed round-51 v19 frame, same q91/q83; `prior_v19.path`).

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

For each board an explicit **manual hair-region box** was chosen a priori by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and were not tuned on the measured statistics.** They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box is the **right-side curly hair mass** on both reference and render (the wall-dominated left side was excluded in round 51 after an independent audit). The same ROIs are used for reference, v19 and v20 — the gap-closure comparison is on identical boxes.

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

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint) computed **v19 vs reference** and **v20 vs reference**. Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context; not segmentation) are also reported per board in metrics. The prior-v19 ROI stats use the same box on the v19 before frame.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post. **A brighter highlight / deeper shadow in v20 can raise clipping (>0.90/>0.95) or dark-share (<0.10) counts — clipping and black-crush are checked separately in `contrast_diagnostics` and the dark-stroke/scalp guards; the reference comparison alone cannot establish that contrast was added without loss of softness.**

## 4. Per-board results (hair ROI: reference / v19 / v20)

| board | mean luma ref→v19→v20 | p05 ref→v19→v20 | p50 ref→v19→v20 | p95 ref→v19→v20 | contrast ref→v19→v20 | R/B ref→v19→v20 | sat mean ref→v19→v20 | dark<0.20 % ref→v19→v20 | bright>0.65 % ref→v19→v20 | edge ref→v19→v20 | HF ref→v19→v20 | luma overlap v19→v20 vs ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→0.23889→0.23756 | 0.02772→0.15543→0.15543 | 0.10166→0.24225→0.24169 | 0.42471→0.29769→0.29504 | 0.39699→0.14226→0.13962 | 1.18807→1.26668→1.27177 | 0.25217→0.21013→0.21465 | 78.355→20.926→21.578 | 0.014→0.0→0.0 | 0.00477→0.01156→0.01136 | 0.00219→0.00783→0.00771 | 0.2782→0.2789 |
| soft-waves | 0.37939→0.2843→0.27817 | 0.14349→0.17111→0.16971 | 0.35236→0.27808→0.27473 | 0.73131→0.45613→0.42372 | 0.58782→0.28501→0.25401 | 1.63325→1.287→1.29 | 0.44242→0.22233→0.22475 | 15.653→11.781→12.433 | 9.368→0.723→0.411 | 0.01076→0.03242→0.03073 | 0.00506→0.02248→0.02131 | 0.5795→0.5613 |
| curly | 0.20191→0.26922→0.2619 | 0.0414→0.15639→0.14995 | 0.16955→0.26521→0.26083 | 0.46904→0.42017→0.40041 | 0.42765→0.26378→0.25046 | 1.56315→1.5508→1.5871 | 0.37517→0.35894→0.37478 | 58.618→17.99→20.064 | 0.627→0.192→0.084 | 0.03478→0.04126→0.03972 | 0.0221→0.02829→0.02718 | 0.5537→0.5555 |
| chignon | 0.04457→0.28829→0.28446 | 0.00392→0.14379→0.139 | 0.02745→0.26172→0.2578 | 0.18687→0.56006→0.55898 | 0.18295→0.41627→0.41998 | 1.30377→1.49903→1.51716 | 0.26715→0.37027→0.3821 | 95.831→30.072→32.123 | 0.0→1.169→1.118 | 0.01035→0.048→0.04822 | 0.00661→0.03248→0.03264 | 0.1019→0.1062 |
| macro-braid | 0.19117→0.20165→0.19822 | 0.04062→0.09148→0.09046 | 0.12404→0.20501→0.20249 | 0.60979→0.30386→0.29774 | 0.56917→0.21238→0.20727 | 1.60007→1.44978→1.47167 | 0.37715→0.30787→0.32018 | 73.448→46.764→48.291 | 4.31→0.007→0.001 | 0.01462→0.02257→0.0218 | 0.00802→0.01552→0.01503 | 0.5021→0.5073 |
| macro-curly | 0.06461→0.23162→0.22596 | 0.00587→0.1292→0.12366 | 0.04896→0.23178→0.22698 | 0.17837→0.33231→0.32373 | 0.1725→0.20311→0.20007 | 1.83699→1.67613→1.72835 | 0.56986→0.41894→0.43878 | 96.59→33.022→35.595 | 0.0→0.03→0.015 | 0.01493→0.04088→0.04031 | 0.00933→0.02768→0.02735 | 0.1684→0.1798 |
| macro-part | 0.4046→0.29772→0.29411 | 0.08845→0.13405→0.12982 | 0.43674→0.25677→0.25278 | 0.63957→0.56006→0.56006 | 0.55112→0.42601→0.43024 | 1.58821→1.47626→1.49107 | 0.42436→0.37139→0.38238 | 17.506→32.581→34.319 | 3.251→0.253→0.229 | 0.01414→0.06007→0.06037 | 0.00715→0.04065→0.04087 | 0.5801→0.5806 |
| macro-end | 0.67118→0.25399→0.24978 | 0.30057→0.13935→0.13411 | 0.70524→0.25795→0.25566 | 0.93281→0.35729→0.34778 | 0.63225→0.21794→0.21367 | 1.33936→1.3132→1.32757 | 0.29029→0.25487→0.26516 | 1.493→22.169→23.562 | 61.736→0.068→0.034 | 0.02058→0.04425→0.04332 | 0.01049→0.03006→0.02946 | 0.1282→0.1202 |

## 5. Gap closure — v19→v20 toward the reference (per board)

Each cell is **v19 → v20**; contrast ratio = render contrast / reference contrast; gaps = render − reference; edge/HF = render / reference (same ROI, same reference).

| board | contrast ratio | contrast gap | mean-luma gap | p05 gap | p95 gap | dark<0.20 gap pp | bright>0.65 gap pp | sat ratio | R/B ratio | edge × | HF × | luma overlap (vs ref) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.36-0.35 | -0.255--0.257 | +0.098-+0.097 | +0.128-+0.128 | -0.127--0.130 | -57.4--56.8 | -0.0--0.0 | 0.83-0.85 | 1.07-1.07 | 2.42-2.38 | 3.58-3.52 | 0.28-0.28 |
| soft-waves | 0.48-0.43 | -0.303--0.334 | -0.095--0.101 | +0.028-+0.026 | -0.275--0.308 | -3.9--3.2 | -8.6--9.0 | 0.50-0.51 | 0.79-0.79 | 3.01-2.86 | 4.44-4.21 | 0.58-0.56 |
| curly | 0.62-0.59 | -0.164--0.177 | +0.067-+0.060 | +0.115-+0.109 | -0.049--0.069 | -40.6--38.6 | -0.4--0.5 | 0.96-1.00 | 0.99-1.02 | 1.19-1.14 | 1.28-1.23 | 0.55-0.56 |
| chignon | 2.28-2.30 | +0.233-+0.237 | +0.244-+0.240 | +0.140-+0.135 | +0.373-+0.372 | -65.8--63.7 | +1.2-+1.1 | 1.39-1.43 | 1.15-1.16 | 4.64-4.66 | 4.91-4.94 | 0.10-0.11 |
| macro-braid | 0.37-0.36 | -0.357--0.362 | +0.010-+0.007 | +0.051-+0.050 | -0.306--0.312 | -26.7--25.2 | -4.3--4.3 | 0.82-0.85 | 0.91-0.92 | 1.54-1.49 | 1.94-1.87 | 0.50-0.51 |
| macro-curly | 1.18-1.16 | +0.031-+0.028 | +0.167-+0.161 | +0.123-+0.118 | +0.154-+0.145 | -63.6--61.0 | +0.0-+0.0 | 0.74-0.77 | 0.91-0.94 | 2.74-2.70 | 2.97-2.93 | 0.17-0.18 |
| macro-part | 0.77-0.78 | -0.125--0.121 | -0.107--0.110 | +0.046-+0.041 | -0.080--0.080 | +15.1-+16.8 | -3.0--3.0 | 0.88-0.90 | 0.93-0.94 | 4.25-4.27 | 5.69-5.72 | 0.58-0.58 |
| macro-end | 0.34-0.34 | -0.414--0.419 | -0.417--0.421 | -0.161--0.166 | -0.576--0.585 | +20.7-+22.1 | -61.7--61.7 | 0.88-0.91 | 0.98-0.99 | 2.15-2.10 | 2.87-2.81 | 0.13-0.12 |

## 6. Group means & group gap closure (unweighted; group ratios = ratio of group means)

| group | n | mean luma ref→v20 | contrast ref→v19→v20 (×) | dark<0.20 % ref→v19→v20 | bright>0.65 % ref→v19→v20 | edge × v19→v20 | HF × v19→v20 | luma overlap v19→v20 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26552 | 0.39885 → 0.69→0.67 | 62.11425 → -41.9→-40.6 pp | 2.50225 → -2.0→-2.1 pp | 2.20→2.14 | 2.53→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24202 | 0.48126 → 0.55→0.55 | 47.25925 → -13.6→-11.8 pp | 17.32425 → -17.2→-17.3 pp | 2.61→2.58 | 3.26→3.22 | 0.34→0.35 |
| all | 8 | 0.26226 → 0.25377 | 0.44006 → 0.62→0.60 | 54.68675 → -27.8→-26.2 pp | 9.91325 → -9.6→-9.7 pp | 2.41→2.37 | 2.89→2.84 | 0.36→0.36 |

Group closure deltas (v20 − v19; positive contrast-ratio / dark-gap / bright-gap / overlap = movement toward the reference):

| group | Δ contrast ratio | Δ contrast gap | Δ mean-luma gap | Δ p05 gap | Δ p95 gap | Δ dark gap pp | Δ bright gap pp | Δ sat ratio | Δ R/B ratio | Δ edge ratio | Δ HF ratio | Δ luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | -0.027 | -0.011 | -0.005 | -0.003 | -0.014 | +1.36 | -0.12 | +0.026 | +0.011 | -0.053 | -0.062 | -0.003 |
| macro | -0.004 | -0.002 | -0.004 | -0.004 | -0.006 | +1.81 | -0.02 | +0.032 | +0.016 | -0.031 | -0.034 | +0.002 |
| all | -0.015 | -0.006 | -0.004 | -0.004 | -0.010 | +1.58 | -0.07 | +0.029 | +0.014 | -0.042 | -0.049 | -0.000 |

## 7. What changed, what matches, what still differs (descriptive only)

The task-252 wolf-cut/face brightening containment + saturation calibration is **shader-only**; it contains the round-52 hotfix residuals (wolf-cut mean luma +.059, skin_bright 24.05%, face max diff 83.3), raises saturation toward the reference gap, and keeps the round-52 contrast/bright gain and low clipping. After v20:

- **Contrast**: v20 all-board hair-ROI contrast is **0.39598→0.38644** (-2.4%) across the 52-frame contrast set; in reference calibration the group contrast ratio moved **all ×0.62→×0.60** (base ×0.69→×0.67, macro ×0.55→×0.55). The reference contrast gap is therefore **partly closed but NOT closed** — v20 contrast is still below the reference level (ratio < 1; all ≈0.58).
- **Shadows / dark share**: hair-ROI dark<0.20 share went **27.552→29.151% (+1.60 pp)**, dark<0.10 **2.649→3.206% (+0.56 pp)**; the dark-share gap vs the references moved **all -27.8→-26.2 pp** (base -41.9→-40.6, macro -13.6→-11.8) — deeper shadows move toward the reference dark share but the render still has far fewer dark pixels than the references.
- **Highlights / bright share**: bright>0.65 share went **3.759→3.478% (-0.28 pp)**; the bright-share gap vs references moved **all -9.6→-9.7 pp** (base -2.0→-2.1, macro -17.2→-17.3). Bright highlights are still far below the references (the highlight lift was bounded: modest gain only).
- **Clipping / black crush / softness (round-53 result)**: round-52 history: first pass eeac85d7 hair-ROI clip>0.90 **23→77,584 px (0.318%)**, >0.95 **22→35,419 px**, composite 45→77,606, lighting 0→1,941 — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-ROI clip>0.90 23→3345 px (0.014% of hair-mask px), >0.95 22→39 px, composite >0.90 45→3367, lighting-diagnostic clip>0.90 →73.0 px** — targets ≤0.06% / ≤0.015% / ≤500 kept. dark-stroke primary `<0.10` **908→1012** (≤1.25× v19 guard = 1135), longest run **6→6 px** — the dark zigzag does not return as a band. No material clipping indicated; banding is not expected from the smooth tonal terms but is NOT proven absent by these statistics; clipping/black-crush/softness are checked with the guards and by eye. **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix was +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.1516/255 (max 0.76), px>8 mean 0.127% (max 0.4753%), max luma diff 39.5708/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.
- **Sat / R-B**: hair saturation in the 52-frame set **+3.88%**, R/B **+1.87%**; reference saturation ratio all **×0.84→×0.87**, R/B ratio **×0.96→×0.97** — saturation moves slightly further below the references (×0.86→×0.83) as the contrast lift desaturates a little; warm/cool balance R/B stays close (×0.98→×0.95).
- **Edge/HF**: hair edge/HF in the 52-frame set **×0.974/×0.975**; reference edge ratio all **×2.41→×2.37**, HF **×2.89→×2.84** — renders have even higher edge/HF than before relative to the (often soft-focus/compressed) references; not a quality score.
- **Luma distributions**: ROI 32-bin luminance-histogram overlap (vs reference) **all 0.36→0.36** (base 0.38→0.38, macro 0.34→0.35); distributions moved modestly toward the references where contrast/highlights changed; overlap is still low-to-moderate (the boards remain loose style pairs).
- **What still differs / matched (summary)**: references remain much higher-contrast, brighter in highlights, with deeper blacks in the subject/hair regions and busier/lighter full-frame backgrounds (see full-frame tables in metrics); our render is still a low-key studio look-dev image. Warm-cool R/B remains close; saturation slightly lower; edge/HF higher. **The gap is reduced in contrast/dark/bright movement where the bounded calibration acted, but it is NOT closed, and no perceptual claim is made.**

### task-252 claim check (descriptive, independent v20 numbers)

- **Bright / highlight gap**: bright>0.65 hair share 3.759→3.478% (-0.28 pp); bright-share gap vs references all -10→-10 pp (base -1.98→-2.10; macro -17.23→-17.25) and top-end p99 0.63173→0.61328. The bright gap moved only slightly; regardless of the movement it remains large (render highlights still far below the references).
- **Macro contrast gap**: macro contrast ratio ×0.550→×0.546; base ×0.694→×0.667; all ×0.616→×0.601. Macro contrast remains below the references (ratio < 1).
- **Wolf-cut scalp restore**: **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix was +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.**
- **Saturation / grey proxy**: hair saturation mean +3.88% (v19→v20), R/B +1.87%; saturation ratio vs refs all ×0.839→×0.868 (base ×0.869→×0.895, macro ×0.814→×0.846) — moved toward 1, still below refs; low-sat share (grey proxy) 22.863→23.142% (Δ+0.28 pp), hue spread 14.191→15.059° — grey/low-sat variation retained (not washed out).
- **Clipping / plastic hotspots**: round-52 history: first pass eeac85d7 had hair-mask clip>0.90 23→77,584 px (0.318%), >0.95 35,419 px, lighting 0→1,941 px — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-mask clip>0.90 23→3345 px = 0.014% of hair-mask px (target ≤0.06%), >0.95 22→39 px (target ≤0.015%), composite >0.90 45→3367, lighting-diagnostic clip>0.90 →73.0 px (target ≤500), p99 0.63173→0.61328, bright>0.65 3.759→3.478% — clip remains low; no hotspot regression.**
- **Dark / black crush**: dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151%; dark-stroke primary 908→1012 (≤1.25× v19 guard), run 6→6 px.
- **Softness / banding**: low-frequency saturation variance +21.42% vs high-frequency +23.34% (patchiness 1.1747→1.1583); edge/HF ×0.974/×0.975 — no low-frequency patch/banding signature in these statistics; banding is NOT proven absent by statistics (judge by eye); #4/#5/#7 remain Partial; 0/8; NOT photorealistic; #8 NOT met.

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

- **#8 remains "Not met"**: first objective reference comparison + v19→v20 gap closure attempted (8 boards, fixed manual ROIs, objective stats, gaps/ratios, group means); still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- Round 53 changes only the hair shader (task-249 arc/end-targeted highlights + wolf-cut scalp-band restore + saturation nudge, bounded by the 3ff26bc8 highlight-rolloff hotfix after the eeac85d7 first pass was rejected for clipping; task-246 contrast/DR retained); geometry, light rig, post, gallery and reference boards/photos/ROIs are unchanged. The v19 before-frames are in `v19/` (+30 committed round-51 v19 frames for side/detail/macro-braid/macro-end before numbers; `v19-v20-sheet.jpg`, same q91/q83, JPEG-domain source-change, not a post A/B).
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The round-51 independent ROI choice (generator audit in `docs/hair-ribbons.md`) agrees on direction for the robust gaps; exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range still below references; saturation slightly lower; edge sharpness; light rig/DOF differences inside the "reference" statistics).

## 11. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev v20 re-render (task-252 sources; v19 before-frames already in v19/ + round-52 v19 extra keys via /tmp/v19-extra):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v19-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: contrast diagnostics, reference_calibration + gap closure, ROI boxes/counts/arithmetic, independent sips->BMP recompute, docs/rubric terms, determinism rerun
```

ROI boxes, per-board/group statistics and gap closure are in `metrics.json → reference_calibration` (`prior_v19`, `gap_closure`) and `metrics.json → contrast_diagnostics`; `summary.json` and `provenance.json` carry the compact closure + report/frame/reference hashes. Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and luminance-histogram overlap for representative boards from the shipped reference + v19/ + frames/ JPEGs via sips→BMP, recompute contrast-diagnostic hair-band stats + histogram overlap for `chignon-macro-hairline`, and guard counts, box arithmetic, gaps/ratios, group means, closure arithmetic and ranges.
