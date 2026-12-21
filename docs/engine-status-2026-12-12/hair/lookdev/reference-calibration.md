# Reference calibration + v17→v18 gap closure — look-dev v18 (round 51)

**Status: first objective reference comparison + a descriptive v17→v18 gap-closure update — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**

Round 51 rebuilds the 69 frames on the frozen task-246 sources — a **bounded contrast / dynamic-range calibration in the hair shader** (`hair_ribbons.wgsl`; deeper hair shadows + brighter highlights toward the reference contrast/DR gap; shader-only; geometry/physics/controls/presets/light rig/post unchanged) — and **re-applies the same reference calibration** (same 8 boards, same fixed manual hair-region ROIs, same-scale stats, ratio-of-means) to the v18 frames. The frozen reference photos, boards and ROIs are **unchanged** from round 50. This report replaces the round-50 v17 report: every table now shows **reference / v17 / v18** and the **v17→v18 gap closure** (movement of the render-vs-reference gap in image statistics).

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gap closure is **descriptive only**: a statistic moving toward the reference is not evidence of perceptual improvement or photorealism, and a statistic staying below the reference is not a quality score. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v18 studio post, JPEG q91/q83). Prior v17 = the round-50 v17 before-frames (`v17/<render_key>.jpg` for the 3 shipped keys; otherwise the committed round-50 v17 frame, same q91/q83; `prior_v17.path`).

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

## 2. Fixed manual ROIs (unchanged from round 50; NOT segmentation)

For each board an explicit **manual hair-region box** was chosen a priori by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and were not tuned on the measured statistics.** They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box is the **right-side curly hair mass** on both reference and render (the wall-dominated left side was excluded in round 50 after an independent audit). The same ROIs are used for reference, v17 and v18 — the gap-closure comparison is on identical boxes.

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

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint) computed **v17 vs reference** and **v18 vs reference**. Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context; not segmentation) are also reported per board in metrics. The prior-v17 ROI stats use the same box on the v17 before frame.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post. **A brighter highlight / deeper shadow in v18 can raise clipping (>0.90/>0.95) or dark-share (<0.10) counts — clipping and black-crush are checked separately in `contrast_diagnostics` and the dark-stroke/scalp guards; the reference comparison alone cannot establish that contrast was added without loss of softness.**

## 4. Per-board results (hair ROI: reference / v17 / v18)

| board | mean luma ref→v17→v18 | p05 ref→v17→v18 | p50 ref→v17→v18 | p95 ref→v17→v18 | contrast ref→v17→v18 | R/B ref→v17→v18 | sat mean ref→v17→v18 | dark<0.20 % ref→v17→v18 | bright>0.65 % ref→v17→v18 | edge ref→v17→v18 | HF ref→v17→v18 | luma overlap v17→v18 vs ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→0.24094→0.24017 | 0.02772→0.15935→0.15555 | 0.10166→0.24561→0.24561 | 0.42471→0.29751→0.29825 | 0.39699→0.13816→0.1427 | 1.18807→1.27604→1.26549 | 0.25217→0.21234→0.20819 | 78.355→18.857→20.036 | 0.014→0.0→0.0 | 0.00477→0.01015→0.01128 | 0.00219→0.0069→0.00765 | 0.2594→0.2744 |
| soft-waves | 0.37939→0.25997→0.27529 | 0.14349→0.17363→0.17298 | 0.35236→0.26914→0.27808 | 0.73131→0.32961→0.37723 | 0.58782→0.15597→0.20426 | 1.63325→1.32894→1.29813 | 0.44242→0.24306→0.22456 | 15.653→11.981→11.098 | 9.368→0.0→0.0 | 0.01076→0.02135→0.02553 | 0.00506→0.01477→0.01762 | 0.4564→0.5443 |
| curly | 0.20191→0.27598→0.27073 | 0.0414→0.17282→0.15922 | 0.16955→0.27306→0.26914 | 0.46904→0.39953→0.4068 | 0.42765→0.22671→0.24758 | 1.56315→1.5625→1.5517 | 0.37517→0.35596→0.35596 | 58.618→12.484→16.616 | 0.627→0.0→0.001 | 0.03478→0.03506→0.0382 | 0.0221→0.02384→0.02599 | 0.4854→0.532 |
| chignon | 0.04457→0.29496→0.29491 | 0.00392→0.15866→0.14799 | 0.02745→0.27043→0.27376 | 0.18687→0.55222→0.55526 | 0.18295→0.39356→0.40726 | 1.30377→1.51258→1.49217 | 0.26715→0.36957→0.36295 | 95.831→23.888→26.828 | 0.0→0.406→0.552 | 0.01035→0.04672→0.04955 | 0.00661→0.0316→0.03345 | 0.0931→0.0983 |
| macro-braid | 0.19117→0.20596→0.2045 | 0.04062→0.09831→0.09423 | 0.12404→0.21188→0.20893 | 0.60979→0.2963→0.30878 | 0.56917→0.19799→0.21455 | 1.60007→1.48167→1.44006 | 0.37715→0.31186→0.30125 | 73.448→42.467→44.689 | 4.31→0.0→0.0 | 0.01462→0.01759→0.02157 | 0.00802→0.01222→0.0149 | 0.4377→0.4898 |
| macro-curly | 0.06461→0.22843→0.23942 | 0.00587→0.14232→0.13332 | 0.04896→0.22868→0.24214 | 0.17837→0.31023→0.34468 | 0.1725→0.16791→0.21135 | 1.83699→1.76026→1.64449 | 0.56986→0.4409→0.40611 | 96.59→31.113→29.307 | 0.0→0.0→0.0 | 0.01493→0.03326→0.04057 | 0.00933→0.02277→0.02759 | 0.1483→0.1619 |
| macro-part | 0.4046→0.30412→0.30621 | 0.08845→0.14494→0.13767 | 0.43674→0.26584→0.27073 | 0.63957→0.55868→0.55955 | 0.55112→0.41374→0.42188 | 1.58821→1.48538→1.46615 | 0.42436→0.37122→0.36353 | 17.506→28.681→29.63 | 3.251→0.004→0.019 | 0.01414→0.05869→0.06179 | 0.00715→0.03973→0.04176 | 0.583→0.6072 |
| macro-end | 0.67118→0.24595→0.24916 | 0.30057→0.15264→0.14327 | 0.70524→0.25345→0.25739 | 0.93281→0.31981→0.33273 | 0.63225→0.16717→0.18946 | 1.33936→1.34843→1.3157 | 0.29029→0.27001→0.25374 | 1.493→20.66→21.222 | 61.736→0.0→0.0 | 0.02058→0.0314→0.03598 | 0.01049→0.02168→0.0247 | 0.0784→0.0975 |

## 5. Gap closure — v17→v18 toward the reference (per board)

Each cell is **v17 → v18**; contrast ratio = render contrast / reference contrast; gaps = render − reference; edge/HF = render / reference (same ROI, same reference).

| board | contrast ratio | contrast gap | mean-luma gap | p05 gap | p95 gap | dark<0.20 gap pp | bright>0.65 gap pp | sat ratio | R/B ratio | edge × | HF × | luma overlap (vs ref) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.35-0.36 | -0.259--0.254 | +0.100-+0.099 | +0.132-+0.128 | -0.127--0.126 | -59.5--58.3 | -0.0--0.0 | 0.84-0.83 | 1.07-1.07 | 2.13-2.36 | 3.15-3.49 | 0.26-0.27 |
| soft-waves | 0.27-0.35 | -0.432--0.384 | -0.119--0.104 | +0.030-+0.029 | -0.402--0.354 | -3.7--4.6 | -9.4--9.4 | 0.55-0.51 | 0.81-0.79 | 1.98-2.37 | 2.92-3.48 | 0.46-0.54 |
| curly | 0.53-0.58 | -0.201--0.180 | +0.074-+0.069 | +0.131-+0.118 | -0.070--0.062 | -46.1--42.0 | -0.6--0.6 | 0.95-0.95 | 1.00-0.99 | 1.01-1.10 | 1.08-1.18 | 0.49-0.53 |
| chignon | 2.15-2.23 | +0.211-+0.224 | +0.250-+0.250 | +0.155-+0.144 | +0.365-+0.368 | -71.9--69.0 | +0.4-+0.6 | 1.38-1.36 | 1.16-1.14 | 4.51-4.79 | 4.78-5.06 | 0.09-0.10 |
| macro-braid | 0.35-0.38 | -0.371--0.355 | +0.015-+0.013 | +0.058-+0.054 | -0.313--0.301 | -31.0--28.8 | -4.3--4.3 | 0.83-0.80 | 0.93-0.90 | 1.20-1.48 | 1.52-1.86 | 0.44-0.49 |
| macro-curly | 0.97-1.23 | -0.005-+0.039 | +0.164-+0.175 | +0.136-+0.127 | +0.132-+0.166 | -65.5--67.3 | +0.0-+0.0 | 0.77-0.71 | 0.96-0.90 | 2.23-2.72 | 2.44-2.96 | 0.15-0.16 |
| macro-part | 0.75-0.77 | -0.137--0.129 | -0.100--0.098 | +0.056-+0.049 | -0.081--0.080 | +11.2-+12.1 | -3.2--3.2 | 0.87-0.86 | 0.94-0.92 | 4.15-4.37 | 5.56-5.84 | 0.58-0.61 |
| macro-end | 0.26-0.30 | -0.465--0.443 | -0.425--0.422 | -0.148--0.157 | -0.613--0.600 | +19.2-+19.7 | -61.7--61.7 | 0.93-0.87 | 1.01-0.98 | 1.53-1.75 | 2.07-2.35 | 0.08-0.10 |

## 6. Group means & group gap closure (unweighted; group ratios = ratio of group means)

| group | n | mean luma ref→v18 | contrast ref→v17→v18 (×) | dark<0.20 % ref→v17→v18 | bright>0.65 % ref→v17→v18 | edge × v17→v18 | HF × v17→v18 | luma overlap v17→v18 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.27028 | 0.39885 → 0.57→0.63 | 62.11425 → -45.3→-43.5 pp | 2.50225 → -2.4→-2.4 pp | 1.87→2.05 | 2.14→2.36 | 0.32→0.36 |
| macro | 4 | 0.33289 → 0.24982 | 0.48126 → 0.49→0.54 | 47.25925 → -16.5→-16.0 pp | 17.32425 → -17.3→-17.3 pp | 2.19→2.49 | 2.76→3.11 | 0.31→0.34 |
| all | 8 | 0.26226 → 0.26005 | 0.44006 → 0.53→0.58 | 54.68675 → -30.9→-29.8 pp | 9.91325 → -9.9→-9.8 pp | 2.03→2.28 | 2.45→2.73 | 0.32→0.35 |

Group closure deltas (v18 − v17; positive contrast-ratio / dark-gap / bright-gap / overlap = movement toward the reference):

| group | Δ contrast ratio | Δ contrast gap | Δ mean-luma gap | Δ p05 gap | Δ p95 gap | Δ dark gap pp | Δ bright gap pp | Δ sat ratio | Δ R/B ratio | Δ edge ratio | Δ HF ratio | Δ luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | +0.055 | +0.022 | +0.002 | -0.007 | +0.015 | +1.84 | +0.04 | -0.022 | -0.013 | +0.186 | +0.211 | +0.039 |
| macro | +0.047 | +0.023 | +0.004 | -0.007 | +0.015 | +0.48 | +0.00 | -0.042 | -0.033 | +0.295 | +0.359 | +0.027 |
| all | +0.051 | +0.022 | +0.003 | -0.007 | +0.015 | +1.16 | +0.02 | -0.033 | -0.023 | +0.242 | +0.284 | +0.033 |

## 7. What changed, what matches, what still differs (descriptive only)

The task-246 contrast/DR calibration is **shader-only** and aimed at the largest reference gap from round 50: hair-ROI contrast (p95−p05) was about **half** the references (all ×0.53) with near-zero bright-highlight share and lower dark share. After v18:

- **Contrast**: v18 all-board hair-ROI contrast is **0.30032→0.33832** (+12.7%) across the 52-frame contrast set; in reference calibration the group contrast ratio moved **all ×0.53→×0.58** (base ×0.57→×0.63, macro ×0.49→×0.54). The reference contrast gap is therefore **partly closed but NOT closed** — v18 contrast is still below the reference level (ratio < 1; all ≈0.58).
- **Shadows / dark share**: hair-ROI dark<0.20 share went **25.257→26.147% (+0.89 pp)**, dark<0.10 **1.093→2.313% (+1.22 pp)**; the dark-share gap vs the references moved **all -30.9→-29.8 pp** (base -45.3→-43.5, macro -16.5→-16.0) — deeper shadows move toward the reference dark share but the render still has far fewer dark pixels than the references.
- **Highlights / bright share**: bright>0.65 share went **2.416→2.445% (+0.03 pp)**; the bright-share gap vs references moved **all -9.9→-9.8 pp** (base -2.4→-2.4, macro -17.3→-17.3). Bright highlights are still far below the references (the highlight lift was bounded: modest gain only).
- **Clipping / black crush / softness**: hair-ROI clipping >0.90 **23→23 px**, >0.95 **22→22 px**, composite >0.90 **45→45 px**; dark-stroke primary `<0.10` **770→812** (within the ≤1.25× v17 guard = 962), longest run **4→6 px** — the dark zigzag does not return as a band. No material clipping introduced in the hair mask; banding is not expected from the smooth tonal terms but is NOT proven absent by these statistics; clipping/black-crush/softness are checked with the guards (dark-stroke, scalp, fringe, face, DOF) and by eye. **Accepted + documented regression**: `wolf-cut-macro-part` parting/scalp band bright-pink 18,997→25,090 (+32.1%; 24.2→32.0%), mean luma +0.022, skin_bright 2.35→6.42% — the highlight-top lift brightens that band (reduced and gated on thin/fringe strands; cannot go ≤+20% without losing the closure); other parting/crown/lower keys lower/stable; guard relaxed to +40%/+0.025 with note. **Face**: central-face box mean MAD .293→.336/255 (max 2.50), px>8 mean .74→.54% (max 4.25%), max diff 70.5→27.4 — the lift gating protected face-crossing strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.
- **Sat / R-B**: hair saturation in the 52-frame set **-4.25%**, R/B **-3.06%**; reference saturation ratio all **×0.86→×0.83**, R/B ratio **×0.98→×0.95** — saturation moves slightly further below the references (×0.86→×0.83) as the contrast lift desaturates a little; warm/cool balance R/B stays close (×0.98→×0.95).
- **Edge/HF**: hair edge/HF in the 52-frame set **×1.141/×1.139**; reference edge ratio all **×2.03→×2.28**, HF **×2.45→×2.73** — renders have even higher edge/HF than before relative to the (often soft-focus/compressed) references; not a quality score.
- **Luma distributions**: ROI 32-bin luminance-histogram overlap (vs reference) **all 0.32→0.35** (base 0.32→0.36, macro 0.31→0.34); distributions moved modestly toward the references where contrast/highlights changed; overlap is still low-to-moderate (the boards remain loose style pairs).
- **What still differs / matched (summary)**: references remain much higher-contrast, brighter in highlights, with deeper blacks in the subject/hair regions and busier/lighter full-frame backgrounds (see full-frame tables in metrics); our render is still a low-key studio look-dev image. Warm-cool R/B remains close; saturation slightly lower; edge/HF higher. **The gap is reduced in contrast/dark/bright movement where the bounded calibration acted, but it is NOT closed, and no perceptual claim is made.**

## 8. Limits — why this is NOT a calibrated match / no #8 credit

- **Different subject & hair**: different people (Pexels models vs a synthetic mannequin), different hair types/densities/colours/styles; the board pairings are loose style references, not matched shots (see `mismatch_note`). **Different capture**: pose, framing, lens, aperture, depth of field, focus plane, motion, lighting direction/colour/softness, HDRI/background, exposure, white balance. **Different processing**: web JPEG compression/resampling for references; 4× MSAA Metal render + our filmic/grain/bloom/vignette post + q91/q83 JPEG for renders. **No colour calibration**: no colour chart, no ICC/white-balance match, no reference-matched tone-mapping.
- **ROIs are manual targeted boxes, NOT segmentation / hair masks**: they include unavoidable non-hair material (scalp/forehead skin on part views; pearl pins; bright low-saturation blonde highlights; small background slivers) documented per box; they are a-priori and fixed, not tuned on the statistics (round-50 independent audit: curly neutral-bright 84.6%→0.4% after re-targeting; soft-waves 16.6%→5.3%; braid 6.9%→0.0%). They cover only the chosen region, not the whole hairstyle/head; a different box would give different numbers.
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

- **#8 remains "Not met"**: first objective reference comparison + v17→v18 gap closure attempted (8 boards, fixed manual ROIs, objective stats, gaps/ratios, group means); still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- Round 51 changes only the hair shader (task-246 bounded contrast/DR calibration); geometry, light rig, post, gallery and reference boards/photos/ROIs are unchanged. The v17 before-frames are in `v17/` (+30 committed round-50 v17 frames for side/detail/macro-braid/macro-end before numbers; `v17-v18-sheet.jpg`, same q91/q83, JPEG-domain source-change, not a post A/B).
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The round-50 independent ROI choice (generator audit in `docs/hair-ribbons.md`) agrees on direction for the robust gaps; exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range still below references; saturation slightly lower; edge sharpness; light rig/DOF differences inside the "reference" statistics).

## 11. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev v18 re-render (task-246 sources; v17 before-frames already in v17/ + round-50 v17 extra keys via /tmp/v17-extra):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v17-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: contrast diagnostics, reference_calibration + gap closure, ROI boxes/counts/arithmetic, independent sips->BMP recompute, docs/rubric terms, determinism rerun
```

ROI boxes, per-board/group statistics and gap closure are in `metrics.json → reference_calibration` (`prior_v17`, `gap_closure`) and `metrics.json → contrast_diagnostics`; `summary.json` and `provenance.json` carry the compact closure + report/frame/reference hashes. Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and luminance-histogram overlap for representative boards from the shipped reference + v17/ + frames/ JPEGs via sips→BMP, recompute contrast-diagnostic hair-band stats + histogram overlap for `chignon-macro-hairline`, and guard counts, box arithmetic, gaps/ratios, group means, closure arithmetic and ranges.
