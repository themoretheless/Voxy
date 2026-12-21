# Reference calibration — first objective render-vs-reference comparison (look-dev v17, round 50)

**Status: first objective reference comparison ATTEMPTED — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**
Round 50 adds `reference_calibration` to look-dev v17. **No shader, geometry, gallery, lighting, post or render change**: the 69 frames are the round-49 v16 frames (byte-identical re-render; sample frame SHA-256 verified unchanged), and every prior diagnostic label/evidence is retained. This report and the `reference_calibration` block in `metrics.json` are the only new evidence. It is a **descriptive, objective first comparison** of the 8 existing reference boards against the corresponding render frames using **fixed manual hair-region ROIs** and same-scale image statistics, plus gaps (render − reference) and ratios (render / reference).

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gaps are descriptive hypotheses only and must not be read as quality scores or as evidence of photorealism. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v16 studio post, JPEG q91/q83).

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

## 2. Fixed manual ROIs (NOT segmentation)

For each board an explicit **manual hair-region box** was chosen by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and are NOT fitted to produce a desired gap in the statistics.** The first draft had obvious wall/background contamination in several reference boxes (curly-closeup ~85% light-grey wall; soft-waves wall; braid shoulder/dress); after the independent audit (generator, task-244) 6 reference boxes and 1 render box were re-targeted once by eye to hair-dominant regions. The retarget decision and its effect are documented in §7; residual contamination is quantified below. They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box was re-targeted after an independent audit flagged that the first left-side box was mostly light-grey wall; the final curly boxes are the **right-side curly hair mass** on both reference and render.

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

Render ROI descriptions: braid: hair-only braid: top hair mass + braid shaft (backdrop mostly excluded; border-connected near-backdrop pixels measured in §7: braid-detail ~6.3%, macro-braid ~15.2%); soft-waves: hair-only soft-waves mass (backdrop mostly excluded; ~3.6% border near-backdrop pixels in §7); curly: right-side curly hair mass beside the face (hair only); chignon: crown/whorl hair + parting scalp band (hair + scalp; small backdrop at corners); macro-braid: hair-only braid: top mass + braid shaft; macro-curly: curly hair mass (hair only); macro-part: crown/parting + pink scalp band + hair (hair + scalp; backdrop at corners); macro-end: dense soft-waves hair + upper ends (hair only; lower wispy backdrop excluded).

## 3. Same-scale statistics

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint). Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context: reference border = actual background/dress/skin; render border = backdrop/floor; NOT segmentation) are also reported per board in metrics.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post.

## 4. Per-board results (hair ROI, reference → render)

Stats table: reference / render per board (gaps and ratios in the next two tables).

| board | mean luma | p05 | p50 | p95 | contrast | R/B | sat mean | sat std | warmth R−B | edge | HF | dark<0.20 % | bright>0.65 % | hue spread° | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→**0.24094** | 0.02772→0.15935 | 0.10166→0.24561 | 0.42471→0.29751 | 0.39699→0.13816 | 1.18807→1.27604 | 0.25217→0.21234 | 0.13323→0.1234 | 0.02505→0.05783 | 0.00477→0.01015 | 0.00219→0.0069 | 78.355→18.857 | 0.014→0.0 | 70.954→10.325 | 0.2594 |
| soft-waves | 0.37939→**0.25997** | 0.14349→0.17363 | 0.35236→0.26914 | 0.73131→0.32961 | 0.58782→0.15597 | 1.63325→1.32894 | 0.44242→0.24306 | 0.1693→0.12577 | 0.18181→0.07415 | 0.01076→0.02135 | 0.00506→0.01477 | 15.653→11.981 | 9.368→0.0 | 4.046→14.172 | 0.4564 |
| curly | 0.20191→**0.27598** | 0.0414→0.17282 | 0.16955→0.27306 | 0.46904→0.39953 | 0.42765→0.22671 | 1.56315→1.5625 | 0.37517→0.35596 | 0.13656→0.17027 | 0.09179→0.12196 | 0.03478→0.03506 | 0.0221→0.02384 | 58.618→12.484 | 0.627→0.0 | 13.68→7.546 | 0.4854 |
| chignon | 0.04457→**0.29496** | 0.00392→0.15866 | 0.02745→0.27043 | 0.18687→0.55222 | 0.18295→0.39356 | 1.30377→1.51258 | 0.26715→0.36957 | 0.24193→0.15094 | 0.0137→0.12071 | 0.01035→0.04672 | 0.00661→0.0316 | 95.831→23.888 | 0.0→0.406 | 51.916→4.94 | 0.0931 |
| macro-braid | 0.19117→**0.20596** | 0.04062→0.09831 | 0.12404→0.21188 | 0.60979→0.2963 | 0.56917→0.19799 | 1.60007→1.48167 | 0.37715→0.31186 | 0.16489→0.18235 | 0.08407→0.08 | 0.01462→0.01759 | 0.00802→0.01222 | 73.448→42.467 | 4.31→0.0 | 23.035→10.062 | 0.4377 |
| macro-curly | 0.06461→**0.22843** | 0.00587→0.14232 | 0.04896→0.22868 | 0.17837→0.31023 | 0.1725→0.16791 | 1.83699→1.76026 | 0.56986→0.4409 | 0.23319→0.16093 | 0.04098→0.12992 | 0.01493→0.03326 | 0.00933→0.02277 | 96.59→31.113 | 0.0→0.0 | 10.387→8.534 | 0.1483 |
| macro-part | 0.4046→**0.30412** | 0.08845→0.14494 | 0.43674→0.26584 | 0.63957→0.55868 | 0.55112→0.41374 | 1.58821→1.48538 | 0.42436→0.37122 | 0.15812→0.14702 | 0.18129→0.119 | 0.01414→0.05869 | 0.00715→0.03973 | 17.506→28.681 | 3.251→0.004 | 7.82→3.268 | 0.583 |
| macro-end | 0.67118→**0.24595** | 0.30057→0.15264 | 0.70524→0.25345 | 0.93281→0.31981 | 0.63225→0.16717 | 1.33936→1.34843 | 0.29029→0.27001 | 0.19371→0.16306 | 0.20293→0.07477 | 0.02058→0.0314 | 0.01049→0.02168 | 1.493→20.66 | 61.736→0.0 | 36.527→13.007 | 0.0784 |

Per-board **gaps (render − reference)** and **ratios (render / reference)**:

| board | luma gap | contrast gap (×) | sat mean gap (×) | sat std gap (×) | R/B gap (×) | warmth gap | edge × | HF × | dark pp gap | bright × | hue spread gap° |
|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | +0.100 | -0.259 (×0.35) | -0.040 (×0.84) | -0.010 (×0.93) | +0.09 (×1.07) | +0.033 | 2.13 | 3.15 | -59.5 | ×0.00 | -60.6 |
| soft-waves | -0.119 | -0.432 (×0.27) | -0.199 (×0.55) | -0.044 (×0.74) | -0.30 (×0.81) | -0.108 | 1.98 | 2.92 | -3.7 | ×0.00 | +10.1 |
| curly | +0.074 | -0.201 (×0.53) | -0.019 (×0.95) | +0.034 (×1.25) | -0.00 (×1.00) | +0.030 | 1.01 | 1.08 | -46.1 | ×0.00 | -6.1 |
| chignon | +0.250 | +0.211 (×2.15) | +0.102 (×1.38) | -0.091 (×0.62) | +0.21 (×1.16) | +0.107 | 4.51 | 4.78 | -71.9 | ×0.00 | -47.0 |
| macro-braid | +0.015 | -0.371 (×0.35) | -0.065 (×0.83) | +0.017 (×1.11) | -0.12 (×0.93) | -0.004 | 1.20 | 1.52 | -31.0 | ×0.00 | -13.0 |
| macro-curly | +0.164 | -0.005 (×0.97) | -0.129 (×0.77) | -0.072 (×0.69) | -0.08 (×0.96) | +0.089 | 2.23 | 2.44 | -65.5 | ×0.00 | -1.9 |
| macro-part | -0.100 | -0.137 (×0.75) | -0.053 (×0.87) | -0.011 (×0.93) | -0.10 (×0.94) | -0.062 | 4.15 | 5.56 | +11.2 | ×0.00 | -4.6 |
| macro-end | -0.425 | -0.465 (×0.26) | -0.020 (×0.93) | -0.031 (×0.84) | +0.01 (×1.01) | -0.128 | 1.53 | 2.07 | +19.2 | ×0.00 | -23.5 |

## 5. Group means (unweighted means of the 4 base / 4 macro / 8 all boards; ratios = ratio of group means)

| group | boards | mean luma ref → render (gap) | contrast ref → render (×) | sat mean ref → render (×) | sat std ref → render (×) | R/B ref → render (×) | warmth ref → render (gap) | edge × | HF × | dark % ref → render (gap) | bright % ref → render (×) | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26796 (+0.076) | 0.39885 → 0.2286 (×0.57) | 0.33423 → 0.29523 (×0.88) | 0.17026 → 0.1426 (×0.84) | 1.42206 → 1.42002 (×1.00) | 0.07809 → 0.09366 (+0.016) | 1.87 | 2.14 | 62.11425 → 16.8025 (-45.3) | 2.50225 → 0.1015 (×0.04) | 0.32 |
| macro | 4 | 0.33289 → 0.24612 (-0.087) | 0.48126 → 0.2367 (×0.49) | 0.41542 → 0.3485 (×0.84) | 0.18748 → 0.16334 (×0.87) | 1.59116 → 1.51894 (×0.95) | 0.12732 → 0.10092 (-0.026) | 2.19 | 2.76 | 47.25925 → 30.73025 (-16.5) | 17.32425 → 0.001 (×0.00) | 0.31 |
| all | 8 | 0.26226 → 0.25704 (-0.005) | 0.44006 → 0.23265 (×0.53) | 0.37482 → 0.32187 (×0.86) | 0.17887 → 0.15297 (×0.86) | 1.50661 → 1.46948 (×0.98) | 0.1027 → 0.09729 (-0.005) | 2.03 | 2.45 | 54.68675 → 23.76638 (-30.9) | 9.91325 → 0.05125 (×0.01) | 0.32 |

Group percentiles / hue spread / warmth (for reference):

| group | p05 ref→render | p50 ref→render | p95 ref→render | hue spread° ref→render |
|---|---|---|---|---|
| base | 0.05413→0.16612 | 0.16275→0.26456 | 0.45298→0.39472 | 35.149→9.24575 |
| macro | 0.10888→0.13455 | 0.32874→0.23996 | 0.59014→0.37126 | 19.44225→8.71775 |
| all | 0.0815→0.15033 | 0.24575→0.25226 | 0.52156→0.38299 | 27.29563→8.98175 |

Global full-frame and peripheral-band (background-ish) context — group means:

| group | full-frame mean luma ref → render | full-frame contrast ref → render | peripheral-band contrast ref → render |
|---|---|---|---|
| base | 0.38518 → 0.22758 | 0.61034 → 0.35423 | 0.5599 → 0.31813 |
| macro | 0.48886 → 0.21206 | 0.69007 → 0.26117 | 0.68583 → 0.23642 |
| all | 0.43702 → 0.21982 | 0.65021 → 0.3077 | 0.62286 → 0.27727 |

(Full per-board full-frame and peripheral stats are in `metrics.json → reference_calibration.boards[*].reference/render.full_frame|peripheral_band`.)

## 6. What matches — and what differs (descriptive only)

- **Overall mean luma is close on average but splits by group**: all-board hair-ROI mean luma reference 0.262 vs render 0.257 (gap −0.005; ×0.98). Underneath: **base** renders are brighter than the reference boxes (0.268 vs 0.192, +0.076 — driven by the near-black chignon reference 0.045 vs render 0.295 and the dark braid reference 0.141 vs render 0.241), while **macro** renders are darker (0.246 vs 0.333, −0.087 — macro-end reference is a bright blonde 0.671 vs render 0.246; macro-part 0.405 vs 0.304; macro-curly 0.065 vs 0.228; macro-braid 0.191 vs 0.206 is close).
- **Contrast is the clearest gap**: render hair-ROI contrast (p95−p05) is about **half** the references — all ×0.53 (0.233 render vs 0.440 reference, mean of board values; see table), base ×0.57, macro ×0.49. References have much wider luma range: deeper blacks (base p05 0.054 vs render 0.166; macro 0.109 vs 0.135) and brighter highlights (base p95 0.453 vs 0.395; macro 0.590 vs 0.371). Our render is a **flatter, low-key midtone** hair rendering; references are high-contrast photographic hair with stronger highlights and deeper shadows. This is the most robust descriptive difference (not a quality score; lighting/post/DOF differ).
- **Bright highlights are almost absent in our hair ROIs**: bright share (>0.65) base reference 2.5% vs render 0.10%, macro 17.3% vs 0.001%; brightest per-board: macro-end reference 61.7% vs render 0.0%, soft-waves reference 9.4% vs 0.0%; curly reference 0.6% vs 0.0%; braid reference 0.0% vs 0.0% (both dark); chignon 0.0% vs 0.4%. Our hair highlights stay below 0.65 in all ROIs (the render's bloom/highlights are low-key).
- **Dark share is lower in renders overall** (all 23.8% vs 54.7%; base 16.8% vs 62.1%; macro 30.7% vs 47.3%), but with big per-board swings (chignon reference 95.8% vs render 23.9%; macro-curly 96.6% vs 31.1%; braid 78.4% vs 18.9%; macro-braid 73.4% vs 42.5%; macro-part reference 17.5% vs render 28.7%; macro-end 1.5% vs 20.7%; soft-waves 15.7% vs 12.0%; curly 58.6% vs 12.5%). The reference set mixes near-black hair in shadow with high-key blonde; our renders sit in a narrower mid-dark band.
- **Saturation mean is slightly lower in renders overall** (all ×0.86; base 0.295 vs 0.334; macro 0.349 vs 0.415) and saturation std is also slightly lower (×0.86). Per board: curly is very close (0.356 vs 0.376), macro-end close (0.270 vs 0.289), braid close (0.21 vs 0.25), chignon slightly higher in render (0.37 vs 0.27), soft-waves lower (0.24 vs 0.44), macro-curly lower (0.44 vs 0.60), macro-part lower (0.37 vs 0.42), macro-braid lower (0.31 vs 0.38). Our brown hair is somewhat less saturated than the reference hair regions.
- **R/B (warm-cool balance) is close overall** — all ×0.98 (base ×1.00, macro ×0.95): curly 1.56 vs 1.56, macro-end 1.35 vs 1.34, braid 1.28 vs 1.19, chignon 1.51 vs 1.30, macro-braid 1.48 vs 1.60, macro-curly 1.76 vs 1.84, macro-part 1.49 vs 1.59, soft-waves 1.33 vs 1.63 (render less warm than the blonde reference). Warmth R−B: base gap +0.016 (render slightly warmer), macro gap −0.026, all −0.005.
- **Edge/HF energy is about 2× higher in renders** (all edge ×2.03, HF ×2.45; base ×1.87/×2.14; macro ×2.19/×2.76) — EXCEPT curly (edge ×1.01, HF ×1.08: the curly-closeup reference is sharp and textured). Renders have sharper, higher-frequency hair edges/strands than the (often soft-focus, resampled, web-compressed, shallow-DOF) reference ROIs. This is a lens/DOF/JPEG/rendering difference, not a quality score.
- **Luminance distributions overlap only modestly**: 32-bin ROI histogram intersection mean 0.32 (base 0.32, macro 0.31); range 0.08 (macro-end: near-white reference vs low-key brown render) to 0.58 (macro-part) and 0.49 (curly), 0.46 (soft-waves), 0.44 (macro-braid). Tone distributions differ materially.
- **Hue spread** is much larger on reference ROIs (mean 35° base, 19° macro) than renders (9°, 9°) — but reference hue spread is inflated by low-saturation dark/bokeh/background/skin pixels in the manual boxes and by multi-coloured backgrounds; weak proxy only, do not interpret as colour cast.
- **Full-frame context**: reference full-frame means 0.385 (base) / 0.489 (macro) vs render 0.228 / 0.212; contrast 0.610/0.690 vs 0.354/0.261; peripheral-band contrast 0.560/0.686 vs 0.318/0.236. The reference photographs are overall brighter and higher-contrast, with busier/lighter backgrounds; our frames are dark-backdrop low-key studio shots (whole-frame and peripheral gaps are expected from content/person/background differences and are not hair measurements).

**What matches (weakly)**: overall mean hair luma on average (×0.98), mean saturation within ~14% (×0.86, lower), warm-cool R/B balance within ~2% overall (×0.98), and curly hair-edge/HF energy (×1.01/×1.08); the macro-braid mean luma is close (0.206 vs 0.191) and macro-curly contrast is close (0.168 vs 0.172). **What differs (robustly)**: hair-ROI contrast (half), bright-highlight share (near zero), dark-share distribution, edge/HF (2×), luminance distribution overlap (0.32), and per-board luma (base brighter, macro darker).

## 7. Limits — why this is NOT a calibrated match / no #8 credit

- **Different subject & hair**: different people (Pexels models vs a synthetic mannequin), different hair types/densities/colours/styles; the board pairings are loose style references, not matched shots (see `mismatch_note`). **Different capture**: pose, framing, lens, aperture, depth of field, focus plane, motion, lighting direction/colour/softness, HDRI/background, exposure, white balance. **Different processing**: web JPEG compression/resampling for references; 4× MSAA Metal render + our filmic/grain/bloom/vignette post + q91/q83 JPEG for renders. **No colour calibration**: no colour chart, no ICC/white-balance match, no reference-matched tone-mapping.
- **ROIs are manual targeted boxes, NOT segmentation / hair masks**: they include unavoidable non-hair material (scalp/forehead skin on part views; pearl pins; bright low-saturation blonde highlights; background slivers) documented per box; they were re-targeted once after the independent audit found wall/background contamination in the first draft (see §7) and are not fitted to the statistics. **Quantified render-side backdrop contamination** (border-connected pixels within RGB distance <20 of the measured backdrop, BFS): braid-detail 6.3%, braid-macro-braid 15.2%, soft-waves-detail 3.6%, all others ≤0.7%. Recomputing the two braid boxes with border-connected near-backdrop pixels excluded: braid contrast .138→.120 (still ≈ reference .397 × 0.30), macro-braid .198→.176 (× 0.32), dark<.20 18.9→13.4% / 42.5→32.1%, mean luma .241→.246 / .206→.220 → the robust headline gaps (contrast ≈ half, render dark share lower, edge/HF higher) persist or widen. Reference-side residuals: chignon ref ~2.4% pink background; soft-waves ref neutral-bright 5.34% (left wall strip); macro-end ref 17.5% neutral-bright/background — all disclosed in the ROI content column/§7. They cover only the chosen region, not the whole hairstyle/head; reference ROIs are not hair-masked, so hair-vs-skin/background proportions differ and affect dark/bright/saturation statistics. A different box would give different numbers (independent audit with its own boxes found the same direction for the main gaps: render contrast ~half, low highlight share, ~2× edge/HF).
- **Only 8 boards**, one image pair each; the reference set mixes near-black hair in shade (chignon, macro-curly) with high-key blonde (macro-end), so group means are small-sample and outlier-sensitive (always read per-board rows; e.g. base contrast ×0.57 is not driven by one board but base mean luma +0.076 is heavily influenced by the near-black chignon reference).
- **No perceptual validation**: no human ratings, no A/B preference, no calibrated reference matching; statistics cannot establish "photorealism" or a "reference match".
- **Gaps are descriptive, not causal**: e.g. "render contrast half" may come from the references' hard light/highlights/background vs our soft studio key + dark backdrop, not only from hair shading; "render edge ×2" is strongly affected by reference blur/JPEG/resampling vs our sharp render. No quality claim is made in either direction.

## 8. What would be required for a real #8 reference match

1. **Matched capture/grooming protocol**: same subject/hair (or a purpose-built reference set), same style/cut, same pose/framing, same camera/lens/DOF, same lighting rig (incl. HDRI/backdrop), same exposure/WB, colour chart + grey card, identical post-processing and JPEG settings; ideally raw references and same-resolution crops.
2. **Hair-only measurement**: hair masks/segmentation for both sides (or matched hair-only ROIs verified by masks), per-region stats (crown/part/ends/silhouette) rather than a few manual boxes; multiple references per style and per lighting condition.
3. **Calibrated colour**: ICC/colour-chart-based white balance and tone curves for both sides; report CIE Lab/ΔE, not only display-referred sRGB luma/R/B.
4. **Perceptual validation**: a blinded human study (pairwise preference / similarity ratings against references, calibrated rubric) and per-criterion perceptual scores — not just image statistics.
5. **Render-side fidelity**: physically based scattering/self-shadow, real lens/DOF, matched highlights so bright-share/contrast distributions can actually overlap; then re-run this comparison and show the gaps close.

## 9. Residuals / what this does not claim

- **#8 remains "Not met"**: first objective reference comparison attempted (8 boards, fixed manual ROIs, objective stats, gaps) — still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- No shader/geometry/gallery/render change in round 50: the v16 frames are unchanged (byte-identical); `reference_calibration` is measurement + documentation only.
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The two independent ROI choices (this report vs the generator's audit in `docs/hair-ribbons.md` Round-50) agree on direction for the main gaps (render contrast ~half, low bright-highlight share, edge/HF higher), while exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range, lower saturation, edge sharpness) which are content/lighting/post as much as hair shading.

## 10. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev re-render (frames byte-identical to v16; reference_calibration computed in Rust from the native references/ + frames/):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v15-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: ROI boxes/counts/arithmetic/ranges, independent sips->BMP recompute of calibration ROIs, docs/rubric terms, determinism rerun
```

The ROI boxes and per-board/group statistics are in `metrics.json → reference_calibration` (plus `summary.json → reference_calibration` and `provenance.json → reference_calibration` for the report + board/frame/reference hashes). Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and the luminance histogram overlap for representative boards from the shipped reference + frame JPEGs via sips→BMP, and guard counts, box arithmetic, gaps/ratios, group means and ranges.
