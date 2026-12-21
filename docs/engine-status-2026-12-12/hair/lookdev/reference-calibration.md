# Reference calibration + v22→v23 gap closure — look-dev v23 (round 56, contrast/bright recovery without re-brightening wisps)

**Status: first objective reference comparison + a descriptive v22→v23 gap-closure update — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**

Round 56 rebuilds the 69 frames on the frozen round-56 sources — **contrast/bright recovery without re-brightening wisps in the hair shader** (deeper shadow foot + long-arc/main-mass glint; shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — re-baselines `hairline_tone_diagnostics` (white-wisp proxy), `contrast_diagnostics` and the same reference calibration (8 boards, fixed manual ROIs, same-scale stats, ratio-of-means) with v22→v23 gap closure. **Goal: recover the contrast/bright given back in round 55 (v22: contrast ratio all .5820/base .6357/macro .5374, bright 3.083% base .284%/macro .054%, mean −1.98%) WITHOUT re-brightening the thin/fringe wisps (round-55 white-wisp gains retained: hairline_roi 2.943%, fringe 1.523%, annulus .682%, rim 1.539%, core 2.077%).

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gap closure is **descriptive only**: a statistic moving toward the reference is not evidence of perceptual improvement or photorealism, and a statistic staying below the reference is not a quality score. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v23 studio post, JPEG q91/q83). Prior v22 = the round-51 v22 before-frames (`v22/<render_key>.jpg` for the 3 shipped keys; otherwise the committed round-51 v22 frame, same q91/q83; `prior_v22.path`).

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

For each board an explicit **manual hair-region box** was chosen a priori by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and were not tuned on the measured statistics.** They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box is the **right-side curly hair mass** on both reference and render (the wall-dominated left side was excluded in round 51 after an independent audit). The same ROIs are used for reference, v22 and v23 — the gap-closure comparison is on identical boxes.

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

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint) computed **v22 vs reference** and **v23 vs reference**. Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context; not segmentation) are also reported per board in metrics. The prior-v22 ROI stats use the same box on the v22 before frame.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post. **A brighter highlight / deeper shadow in v23 can raise clipping (>0.90/>0.95) or dark-share (<0.10) counts — clipping and black-crush are checked separately in `contrast_diagnostics` and the dark-stroke/scalp guards; the reference comparison alone cannot establish that contrast was added without loss of softness.**

## 4. Per-board results (hair ROI: reference / v22 / v23)

| board | mean luma ref→v22→v23 | p05 ref→v22→v23 | p50 ref→v22→v23 | p95 ref→v22→v23 | contrast ref→v22→v23 | R/B ref→v22→v23 | sat mean ref→v22→v23 | dark<0.20 % ref→v22→v23 | bright>0.65 % ref→v22→v23 | edge ref→v22→v23 | HF ref→v22→v23 | luma overlap v22→v23 vs ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→0.23674→0.23704 | 0.02772→0.15331→0.15422 | 0.10166→0.24169→0.24169 | 0.42471→0.29377→0.29433 | 0.39699→0.14046→0.14011 | 1.18807→1.27296→1.27201 | 0.25217→0.21593→0.21523 | 78.355→21.987→21.832 | 0.014→0.0→0.0 | 0.00477→0.01112→0.01122 | 0.00219→0.00755→0.00761 | 0.2783→0.2786 |
| soft-waves | 0.37939→0.26983→0.2743 | 0.14349→0.16719→0.16817 | 0.35236→0.27275→0.27416 | 0.73131→0.38073→0.40041 | 0.58782→0.21354→0.23224 | 1.63325→1.31258→1.30094 | 0.44242→0.23604→0.22991 | 15.653→13.533→12.918 | 9.368→0.066→0.152 | 0.01076→0.02876→0.02984 | 0.00506→0.01985→0.02063 | 0.5335→0.5495 |
| curly | 0.20191→0.2577→0.25864 | 0.0414→0.14771→0.14799 | 0.16955→0.25794→0.25902 | 0.46904→0.38771→0.38968 | 0.42765→0.24→0.24169 | 1.56315→1.60742→1.59882 | 0.37517→0.38281→0.37963 | 58.618→21.134→20.836 | 0.627→0.017→0.019 | 0.03478→0.03841→0.03861 | 0.0221→0.02622→0.02635 | 0.5515→0.5525 |
| chignon | 0.04457→0.28363→0.2837 | 0.00392→0.13843→0.1384 | 0.02745→0.2567→0.25672 | 0.18687→0.55868→0.55868 | 0.18295→0.42025→0.42028 | 1.30377→1.51355→1.51178 | 0.26715→0.37949→0.37896 | 95.831→32.518→32.516 | 0.0→1.051→1.052 | 0.01035→0.04835→0.0483 | 0.00661→0.03274→0.0327 | 0.1061→0.1062 |
| macro-braid | 0.19117→0.19547→0.19676 | 0.04062→0.09004→0.09004 | 0.12404→0.20109→0.20109 | 0.60979→0.29267→0.2952 | 0.56917→0.20263→0.20516 | 1.60007→1.48411→1.47631 | 0.37715→0.32638→0.3231 | 73.448→49.604→48.902 | 4.31→0.0→0.0 | 0.01462→0.02078→0.02134 | 0.00802→0.01437→0.01476 | 0.5069→0.5074 |
| macro-curly | 0.06461→0.22039→0.22334 | 0.00587→0.12122→0.12198 | 0.04896→0.22083→0.22429 | 0.17837→0.31544→0.31996 | 0.1725→0.19422→0.19798 | 1.83699→1.76202→1.74057 | 0.56986→0.45004→0.44339 | 96.59→38.391→36.859 | 0.0→0.003→0.004 | 0.01493→0.03895→0.03969 | 0.00933→0.02649→0.02698 | 0.1852→0.1833 |
| macro-part | 0.4046→0.2935→0.29347 | 0.08845→0.12956→0.12956 | 0.43674→0.25154→0.25143 | 0.63957→0.56006→0.56006 | 0.55112→0.43051→0.43051 | 1.58821→1.48466→1.48467 | 0.42436→0.37858→0.37876 | 17.506→34.585→34.624 | 3.251→0.188→0.189 | 0.01414→0.06058→0.06058 | 0.00715→0.041→0.04101 | 0.5823→0.5824 |
| macro-end | 0.67118→0.24611→0.24894 | 0.30057→0.13231→0.13287 | 0.70524→0.25345→0.25483 | 0.93281→0.33944→0.34726 | 0.63225→0.20713→0.21439 | 1.33936→1.33795→1.33123 | 0.29029→0.27102→0.26754 | 1.493→24.771→24.093 | 61.736→0.027→0.045 | 0.02058→0.04213→0.0436 | 0.01049→0.02866→0.02964 | 0.1132→0.1203 |

## 5. Gap closure — v22→v23 toward the reference (per board)

Each cell is **v22 → v23**; contrast ratio = render contrast / reference contrast; gaps = render − reference; edge/HF = render / reference (same ROI, same reference).

| board | contrast ratio | contrast gap | mean-luma gap | p05 gap | p95 gap | dark<0.20 gap pp | bright>0.65 gap pp | sat ratio | R/B ratio | edge × | HF × | luma overlap (vs ref) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.35-0.35 | -0.257--0.257 | +0.096-+0.096 | +0.126-+0.127 | -0.131--0.130 | -56.4--56.5 | -0.0--0.0 | 0.86-0.85 | 1.07-1.07 | 2.33-2.35 | 3.45-3.47 | 0.28-0.28 |
| soft-waves | 0.36-0.40 | -0.374--0.356 | -0.110--0.105 | +0.024-+0.025 | -0.351--0.331 | -2.1--2.7 | -9.3--9.2 | 0.53-0.52 | 0.80-0.80 | 2.67-2.77 | 3.92-4.08 | 0.53-0.55 |
| curly | 0.56-0.57 | -0.188--0.186 | +0.056-+0.057 | +0.106-+0.107 | -0.081--0.079 | -37.5--37.8 | -0.6--0.6 | 1.02-1.01 | 1.03-1.02 | 1.10-1.11 | 1.19-1.19 | 0.55-0.55 |
| chignon | 2.30-2.30 | +0.237-+0.237 | +0.239-+0.239 | +0.135-+0.134 | +0.372-+0.372 | -63.3--63.3 | +1.1-+1.1 | 1.42-1.42 | 1.16-1.16 | 4.67-4.67 | 4.95-4.95 | 0.11-0.11 |
| macro-braid | 0.36-0.36 | -0.367--0.364 | +0.004-+0.006 | +0.049-+0.049 | -0.317--0.315 | -23.8--24.5 | -4.3--4.3 | 0.87-0.86 | 0.93-0.92 | 1.42-1.46 | 1.79-1.84 | 0.51-0.51 |
| macro-curly | 1.13-1.15 | +0.022-+0.025 | +0.156-+0.159 | +0.115-+0.116 | +0.137-+0.142 | -58.2--59.7 | +0.0-+0.0 | 0.79-0.78 | 0.96-0.95 | 2.61-2.66 | 2.84-2.89 | 0.19-0.18 |
| macro-part | 0.78-0.78 | -0.121--0.121 | -0.111--0.111 | +0.041-+0.041 | -0.080--0.080 | +17.1-+17.1 | -3.1--3.1 | 0.89-0.89 | 0.93-0.93 | 4.28-4.28 | 5.73-5.74 | 0.58-0.58 |
| macro-end | 0.33-0.34 | -0.425--0.418 | -0.425--0.422 | -0.168--0.168 | -0.593--0.586 | +23.3-+22.6 | -61.7--61.7 | 0.93-0.92 | 1.00-0.99 | 2.05-2.12 | 2.73-2.83 | 0.11-0.12 |

## 6. Group means & group gap closure (unweighted; group ratios = ratio of group means)

| group | n | mean luma ref→v23 | contrast ref→v22→v23 (×) | dark<0.20 % ref→v22→v23 | bright>0.65 % ref→v22→v23 | edge × v22→v23 | HF × v22→v23 | luma overlap v22→v23 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26342 | 0.39885 → 0.64→0.65 | 62.11425 → -39.8→-40.1 pp | 2.50225 → -2.2→-2.2 pp | 2.09→2.11 | 2.40→2.43 | 0.37→0.37 |
| macro | 4 | 0.33289 → 0.24063 | 0.48126 → 0.54→0.54 | 47.25925 → -10.4→-11.1 pp | 17.32425 → -17.3→-17.3 pp | 2.53→2.57 | 3.16→3.21 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25202 | 0.44006 → 0.58→0.59 | 54.68675 → -25.1→-25.6 pp | 9.91325 → -9.7→-9.7 pp | 2.31→2.35 | 2.77→2.81 | 0.36→0.36 |

Group closure deltas (v23 − v22; positive contrast-ratio / dark-gap / bright-gap / overlap = movement toward the reference):

| group | Δ contrast ratio | Δ contrast gap | Δ mean-luma gap | Δ p05 gap | Δ p95 gap | Δ dark gap pp | Δ bright gap pp | Δ sat ratio | Δ R/B ratio | Δ edge ratio | Δ HF ratio | Δ luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | +0.013 | +0.005 | +0.001 | +0.001 | +0.006 | -0.27 | +0.02 | -0.008 | -0.004 | +0.022 | +0.026 | +0.004 |
| macro | +0.007 | +0.003 | +0.002 | +0.000 | +0.004 | -0.72 | +0.01 | -0.008 | -0.006 | +0.043 | +0.053 | +0.002 |
| all | +0.009 | +0.004 | +0.002 | +0.000 | +0.005 | -0.49 | +0.01 | -0.008 | -0.005 | +0.033 | +0.040 | +0.003 |

## 7. What changed, what matches, what still differs (descriptive only)

The round-56 change is **shader-only**: a deeper shadow foot (restores contrast / p05 / dark share) + long-arc/main-mass glint (restores p95/p99/bright on the main mass, gated so thin/fringe wisps are not re-brightened) — it re-baselines hairline-tone, contrast/highlights/saturation and all diagnostics against v22. After v23:

- **Contrast**: v23 all-board hair-ROI contrast is **0.36667→0.37134** (+1.3%) across the 52-frame contrast set; in reference calibration the group contrast ratio moved **all ×0.58→×0.59** (base ×0.64→×0.65, macro ×0.54→×0.54). The reference contrast gap is therefore **partly closed but NOT closed** — v23 contrast is still below the reference level (ratio < 1; all ≈0.58).
- **Shadows / dark share**: hair-ROI dark<0.20 share went **30.477→29.812% (-0.66 pp)**, dark<0.10 **3.416→3.362% (-0.05 pp)**; the dark-share gap vs the references moved **all -25.1→-25.6 pp** (base -39.8→-40.1, macro -10.4→-11.1) — deeper shadows move toward the reference dark share but the render still has far fewer dark pixels than the references.
- **Highlights / bright share**: bright>0.65 share went **3.083→3.111% (+0.03 pp)**; the bright-share gap vs references moved **all -9.7→-9.7 pp** (base -2.2→-2.2, macro -17.3→-17.3). Bright highlights are still far below the references (the highlight lift was bounded: modest gain only).
- **Clipping / black crush / softness (round-56 result)**: round-52 history: first pass eeac85d7 hair-ROI clip>0.90 **23→77,584 px (0.318%)**, >0.95 **22→35,419 px**, composite 45→77,606, lighting 0→1,941 — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-ROI clip>0.90 23→1037 px (0.004% of hair-mask px), >0.95 22→25 px, composite >0.90 45→1059, lighting-diagnostic clip>0.90 →22.0 px** — targets ≤0.06% / ≤0.015% / ≤500 kept. dark-stroke primary `<0.10` **1059→1061** (≤1.25× v22 guard = 1323), longest run **7→7 px** — the dark zigzag does not return as a band. No material clipping indicated; banding is not expected from the smooth tonal terms but is NOT proven absent by these statistics; clipping/black-crush/softness are checked with the guards and by eye. **Parting/scalp: `wolf-cut-macro-part` RESTORED / over-contained — bright-pink 17,811→18,057 (+1.4% vs v22; now below the pre-246 18,997 baseline), mean luma 0.3783→0.3779 (+0.0122 vs v18; was +.0442 in v22), skin_bright 14.00→14.02% — restored toward (slightly above) the v18 baseline; honest over-containment noted (still above v18's 6.4% skin).** **Face**: central-face box MAD mean 0.057/255 (max 0.32), px>8 mean 0.0025% (max 0.011%), max luma diff 12.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.
- **Sat / R-B**: hair saturation in the 52-frame set **-1.39%**, R/B **-0.78%**; reference saturation ratio all **×0.88→×0.87** (base ×0.91→×0.90, macro ×0.86→×0.85), R/B ratio **×0.98→×0.97** — saturation ratio held (slightly lower than v22; still below the references), warm/cool balance R/B stays close (×.98→×.98); main-grey low-sat 22.12→20.62%.
- **Edge/HF**: hair edge/HF in the 52-frame set **×1.014/×1.014**; reference edge ratio all **×2.31→×2.35**, HF **×2.77→×2.81** — renders have even higher edge/HF than before relative to the (often soft-focus/compressed) references; not a quality score.
- **Luma distributions**: ROI 32-bin luminance-histogram overlap (vs reference) **all 0.36→0.36** (base 0.37→0.37, macro 0.35→0.35); distributions moved modestly toward the references where contrast/highlights changed; overlap is still low-to-moderate (the boards remain loose style pairs).
- **What still differs / matched (summary) — round-56 recovery (honest)**: references remain much higher-contrast, brighter in highlights, with deeper blacks in the subject/hair regions and busier/lighter full-frame backgrounds. **Round-56 contrast/bright recovery (deeper shadow foot + long-arc/main-mass glint): contrast 0.36667→0.37134 (+1.28%), mean luma +0.84%, p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272, bright>0.65 3.083→3.111%; gap contrast ratio all ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54); bright gap -9.74→-9.73 pp; dark gap -25.12→-25.61 pp; sat ratio ×0.880→×0.873, R/B ×0.977→×0.972; overlap 0.357→0.360; clip>0.90 1016→1037 px; dark-stroke primary 1059→1061. **White-wisp proxy (retained?)**: hairline_roi 2.9428→3.0275%, fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821%; main-body grey low-sat 20.622→21.806%, sat std 0.17455→0.17397, hue 14.839→14.812°. **Honest: contrast/bright recovery vs v22 (see numbers); still far below the references; wisp gains held; no calibrated match; no perceptual claim; #8 NOT met; 0/8.**

### Hairline / halo tone diagnostics (v22→v23; white-wisp proxy + main-body grey proxy)

- **White-wisp proxy (luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22; fixed v23 hair mask both sides)**: **hairline_roi 2.9428→3.0275%** (13344→13728 px), **fringe_band 1.5225→1.5846%**, **halo_annulus 0.6779→0.7708%**, **escape_rim 1.5318→1.7325%**, main_core 2.081→2.2821% (control).
- **Main-body grey proxy (colour_diagnostics totals, 52 frames)**: low-sat share **20.622→21.806%**, saturation std 0.17455→0.17397, hue spread 14.839→14.812°, low-sat patchiness 0.9656→0.9211 — grey class retained in the main mass while hairline/halo whites drop.
- **Verdict (descriptive)**: hairline/halo tone v22→v23 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.94%→3.03% (2.8777%; 13344→13728 px); fringe_band 1.52%→1.58% (4.0761%; 2576→2681 px); halo_annulus 0.68%→0.77% (13.7086%; 55943→63612 px); escape_rim 1.53%→1.73% (13.0971%; 115079→130151 px); main_core 2.08%→2.28% (9.6616%; 351495→385455 px). Main-body grey proxy: low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue spread 14.84→14.81°, low-sat patchiness 0.966→0.921. Descriptive proxy only (not a strand count); NOT a perceptual score.

### round-56 claim check (descriptive, independent v23 numbers)

- **Hairline/halo white-wisp**: hairline_roi 2.9428→3.0275% (13344→13728 px; strict 0.836→0.8976%), fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821% — did the hairline/halo whites drop without the main core rising?
- **Main-body grey retained**: low-sat share 20.622→21.806%, saturation std 0.17455→0.17397, hue spread 14.839→14.812° — grey class kept in the main mass (see hairline-tone section).
- **Bright / highlight gap**: bright>0.65 hair share 3.083→3.111% (+0.03 pp); bright-share gap vs references all -10→-10 pp (base -2.22→-2.20; macro -17.27→-17.26) and top-end p99 0.58307→0.59272. The bright gap moved only slightly; regardless of the movement it remains large (render highlights still far below the references).
- **Macro contrast gap**: macro contrast ratio ×0.537→×0.544; base ×0.636→×0.648; all ×0.582→×0.592. Macro contrast remains below the references (ratio < 1).
- **Wolf-cut scalp restore**: **Parting/scalp: `wolf-cut-macro-part` RESTORED / over-contained — bright-pink 17,811→18,057 (+1.4% vs v22; now below the pre-246 18,997 baseline), mean luma 0.3783→0.3779 (+0.0122 vs v18; was +.0442 in v22), skin_bright 14.00→14.02% — restored toward (slightly above) the v18 baseline; honest over-containment noted (still above v18's 6.4% skin).**
- **Saturation / grey proxy**: hair saturation mean -1.39% (v22→v23), R/B -0.78%; saturation ratio vs refs all ×0.880→×0.873 (base ×0.908→×0.900, macro ×0.858→×0.850) — moved toward 1, still below refs; low-sat share (grey proxy) 20.622→21.806% (Δ+1.19 pp), hue spread 14.839→14.812° — grey/low-sat variation retained (not washed out).
- **Clipping / plastic hotspots**: round-52 history: first pass eeac85d7 had hair-mask clip>0.90 23→77,584 px (0.318%), >0.95 35,419 px, lighting 0→1,941 px — rejected; hotfix 3ff26bc8 (rolloff) bounded it (3,222 px = 0.0132%; 42 px; lighting 70). **After task-252: hair-mask clip>0.90 23→1037 px = 0.004% of hair-mask px (target ≤0.06%), >0.95 22→25 px (target ≤0.015%), composite >0.90 45→1059, lighting-diagnostic clip>0.90 →22.0 px (target ≤500), p99 0.58307→0.59272, bright>0.65 3.083→3.111% — clip remains low; no hotspot regression.**
- **Dark / black crush**: dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812%; dark-stroke primary 1059→1061 (≤1.25× v22 guard), run 7→7 px.
- **Softness / banding**: low-frequency saturation variance -0.55% vs high-frequency -0.62% (patchiness 1.2182→1.2191); edge/HF ×1.014/×1.014 — no low-frequency patch/banding signature in these statistics; banding is NOT proven absent by statistics (judge by eye); #4/#5/#7 remain Partial; 0/8; NOT photorealistic; #8 NOT met.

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

- **#8 remains "Not met"**: first objective reference comparison + v22→v23 gap closure attempted (8 boards, fixed manual ROIs, objective stats, gaps/ratios, group means); still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- Round 56 changes only the hair shader (round-56 contrast/bright recovery: deeper shadow foot + long-arc/main-mass glint, gated to keep the round-55 wisp gains; round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained); geometry, light rig, post, gallery and reference boards/photos/ROIs are unchanged. The v22 before-frames are in `v22/` (+30 committed round-54 v22 frames for side/detail/macro-braid/macro-end before numbers; `v22-v23-sheet.jpg`, same q91/q83, JPEG-domain source-change, not a post A/B).
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The round-51 independent ROI choice (generator audit in `docs/hair-ribbons.md`) agrees on direction for the robust gaps; exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range still below references; saturation slightly lower; edge sharpness; light rig/DOF differences inside the "reference" statistics).

## 11. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev v23 re-render (round-56 sources; v22 before-frames already in v22/ + round-54 v22 extra keys via /tmp/v22-extra):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v22-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: contrast diagnostics, reference_calibration + gap closure, ROI boxes/counts/arithmetic, independent sips->BMP recompute, docs/rubric terms, determinism rerun
```

ROI boxes, per-board/group statistics and gap closure are in `metrics.json → reference_calibration` (`prior_v22`, `gap_closure`) and `metrics.json → contrast_diagnostics`; `summary.json` and `provenance.json` carry the compact closure + report/frame/reference hashes. Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and luminance-histogram overlap for representative boards from the shipped reference + v22/ + frames/ JPEGs via sips→BMP, recompute contrast-diagnostic hair-band stats + histogram overlap for `chignon-macro-hairline`, and guard counts, box arithmetic, gaps/ratios, group means, closure arithmetic and ranges.
