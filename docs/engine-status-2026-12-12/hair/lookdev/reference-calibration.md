# Reference calibration + v18→v19 gap closure — look-dev v19 (round 52, task-249 hotfix 3ff26bc8)

**Status: first objective reference comparison + a descriptive v18→v19 gap-closure update — NOT a calibrated match, no perceptual score; rubric #8 still NOT met; 0/8.**

Round 52 rebuilds the 69 frames on the frozen task-249 sources — **arc/end-targeted highlights + wolf-cut scalp-band restore + saturation nudge in the hair shader** — after the first pass (**eeac85d7**) was rejected for a clipping/hotspot regression (hair-mask clip>0.90 23→77,584 px = 0.318% of hair-mask px; >0.95 35,419 px; lighting clip 0→1,941 px; p99 .641). **HOTFIX FINAL 3ff26bc8** adds a **soft in-shader highlight rolloff/shoulder** (HAIR_ROLL_KNEE .46, HAIR_ROLL_WIDTH .14) that caps hotspot peaks while leaving mid/high tones (bright>.65) untouched, with the same arc/end lift/glint gates and shadows; shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-246 contrast/DR retained — and **re-applies the same reference calibration** (same 8 boards, same fixed manual hair-region ROIs, same-scale stats, ratio-of-means) to the v19 frames.

**It is explicitly NOT a calibrated match and NOT a perceptual similarity score.** The reference photos are of different people, hair types, styles, poses, lighting, lenses, depth of field, post-processing and JPEG compression than the synthetic mannequin studio look-dev renders; several board pairings are deliberately loose "style reference boards" (see each board's `mismatch_note` and the limits section). Gap closure is **descriptive only**: a statistic moving toward the reference is not evidence of perceptual improvement or photorealism, and a statistic staying below the reference is not a quality score. A real #8 match would require a matched capture protocol and a perceptual study (see "What would be required").

## 1. What was compared

8 boards = 4 base + 4 macro. Reference = native Pexels JPEG in `references/` (1600 px wide, varying height); render = shipped 1920×1080 `frames/<render_key>.jpg` (v19 studio post, JPEG q91/q83). Prior v18 = the round-51 v18 before-frames (`v18/<render_key>.jpg` for the 3 shipped keys; otherwise the committed round-51 v18 frame, same q91/q83; `prior_v18.path`).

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

For each board an explicit **manual hair-region box** was chosen a priori by eye on the reference photo and an analogous hair crop on the render frame (fractions `x0,y0,x1,y1` of each image; pixel boxes and descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference.roi` / `.render.roi`). **These boxes are targeted hair-region crops, NOT segmentation or a hair mask, and were not tuned on the measured statistics.** They unavoidably include small amounts of other material where unavoidable — scalp/skin/forehead on part views, pearl pins on the macro-braid reference, bright low-saturation blonde highlights on the macro-end reference — and are documented per box. The curly-closeup reference box is the **right-side curly hair mass** on both reference and render (the wall-dominated left side was excluded in round 51 after an independent audit). The same ROIs are used for reference, v18 and v19 — the gap-closure comparison is on identical boxes.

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

Both sides are decoded JPEG pixels, same definitions and scale: Rec.709 luma 0–1; contrast = p95 − p05 (luma); R/B = mean R / mean B; saturation = HSV (max−min)/max (mean and std); warmth = mean (R−B) (0–1, also 8-bit); edge energy = mean |Δluma| over right/down neighbour pairs inside the ROI; HF energy = mean |luma − 3×3 mean| over pixels with ≥6 ROI neighbours; dark share = % ROI pixels with luma < 0.20; bright share = % with luma > 0.65; hue spread = circular std of HSV hue (deg, from the mean resultant length); `luma_hist_overlap_32` = 32-bin ROI luminance histogram intersection (1 = identical distribution, 0 = disjoint) computed **v18 vs reference** and **v19 vs reference**. Full-frame stats and a **12%-border `peripheral_band`** (coarse "background-ish" context; not segmentation) are also reported per board in metrics. The prior-v18 ROI stats use the same box on the v18 before frame.

**Caveats on individual stats**: hue spread on reference ROIs is inflated by low-saturation dark/bokeh/background/skin pixels inside the manual boxes (e.g. braid reference 71°, chignon 52°) — treat it as a weak proxy, not a colour-difference measure. Edge/HF depend strongly on lens, focus/DOF, resampling and JPEG; they are not quality scores. Reference JPEGs are web-compressed and resampled; renders are 4× MSAA offscreen Metal with studio post. **A brighter highlight / deeper shadow in v19 can raise clipping (>0.90/>0.95) or dark-share (<0.10) counts — clipping and black-crush are checked separately in `contrast_diagnostics` and the dark-stroke/scalp guards; the reference comparison alone cannot establish that contrast was added without loss of softness.**

## 4. Per-board results (hair ROI: reference / v18 / v19)

| board | mean luma ref→v18→v19 | p05 ref→v18→v19 | p50 ref→v18→v19 | p95 ref→v18→v19 | contrast ref→v18→v19 | R/B ref→v18→v19 | sat mean ref→v18→v19 | dark<0.20 % ref→v18→v19 | bright>0.65 % ref→v18→v19 | edge ref→v18→v19 | HF ref→v18→v19 | luma overlap v18→v19 vs ref |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.14068→0.24017→0.23889 | 0.02772→0.15555→0.15543 | 0.10166→0.24561→0.24225 | 0.42471→0.29825→0.29769 | 0.39699→0.1427→0.14226 | 1.18807→1.26549→1.26668 | 0.25217→0.20819→0.21013 | 78.355→20.036→20.926 | 0.014→0.0→0.0 | 0.00477→0.01128→0.01156 | 0.00219→0.00765→0.00783 | 0.2744→0.2782 |
| soft-waves | 0.37939→0.27529→0.2843 | 0.14349→0.17298→0.17111 | 0.35236→0.27808→0.27808 | 0.73131→0.37723→0.45613 | 0.58782→0.20426→0.28501 | 1.63325→1.29813→1.287 | 0.44242→0.22456→0.22233 | 15.653→11.098→11.781 | 9.368→0.0→0.723 | 0.01076→0.02553→0.03242 | 0.00506→0.01762→0.02248 | 0.5443→0.5795 |
| curly | 0.20191→0.27073→0.26922 | 0.0414→0.15922→0.15639 | 0.16955→0.26914→0.26521 | 0.46904→0.4068→0.42017 | 0.42765→0.24758→0.26378 | 1.56315→1.5517→1.5508 | 0.37517→0.35596→0.35894 | 58.618→16.616→17.99 | 0.627→0.001→0.192 | 0.03478→0.0382→0.04126 | 0.0221→0.02599→0.02829 | 0.532→0.5537 |
| chignon | 0.04457→0.29491→0.28829 | 0.00392→0.14799→0.14379 | 0.02745→0.27376→0.26172 | 0.18687→0.55526→0.56006 | 0.18295→0.40726→0.41627 | 1.30377→1.49217→1.49903 | 0.26715→0.36295→0.37027 | 95.831→26.828→30.072 | 0.0→0.552→1.169 | 0.01035→0.04955→0.048 | 0.00661→0.03345→0.03248 | 0.0983→0.1019 |
| macro-braid | 0.19117→0.2045→0.20165 | 0.04062→0.09423→0.09148 | 0.12404→0.20893→0.20501 | 0.60979→0.30878→0.30386 | 0.56917→0.21455→0.21238 | 1.60007→1.44006→1.44978 | 0.37715→0.30125→0.30787 | 73.448→44.689→46.764 | 4.31→0.0→0.007 | 0.01462→0.02157→0.02257 | 0.00802→0.0149→0.01552 | 0.4898→0.5021 |
| macro-curly | 0.06461→0.23942→0.23162 | 0.00587→0.13332→0.1292 | 0.04896→0.24214→0.23178 | 0.17837→0.34468→0.33231 | 0.1725→0.21135→0.20311 | 1.83699→1.64449→1.67613 | 0.56986→0.40611→0.41894 | 96.59→29.307→33.022 | 0.0→0.0→0.03 | 0.01493→0.04057→0.04088 | 0.00933→0.02759→0.02768 | 0.1619→0.1684 |
| macro-part | 0.4046→0.30621→0.29772 | 0.08845→0.13767→0.13405 | 0.43674→0.27073→0.25677 | 0.63957→0.55955→0.56006 | 0.55112→0.42188→0.42601 | 1.58821→1.46615→1.47626 | 0.42436→0.36353→0.37139 | 17.506→29.63→32.581 | 3.251→0.019→0.253 | 0.01414→0.06179→0.06007 | 0.00715→0.04176→0.04065 | 0.6072→0.5801 |
| macro-end | 0.67118→0.24916→0.25399 | 0.30057→0.14327→0.13935 | 0.70524→0.25739→0.25795 | 0.93281→0.33273→0.35729 | 0.63225→0.18946→0.21794 | 1.33936→1.3157→1.3132 | 0.29029→0.25374→0.25487 | 1.493→21.222→22.169 | 61.736→0.0→0.068 | 0.02058→0.03598→0.04425 | 0.01049→0.0247→0.03006 | 0.0975→0.1282 |

## 5. Gap closure — v18→v19 toward the reference (per board)

Each cell is **v18 → v19**; contrast ratio = render contrast / reference contrast; gaps = render − reference; edge/HF = render / reference (same ROI, same reference).

| board | contrast ratio | contrast gap | mean-luma gap | p05 gap | p95 gap | dark<0.20 gap pp | bright>0.65 gap pp | sat ratio | R/B ratio | edge × | HF × | luma overlap (vs ref) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| braid | 0.36-0.36 | -0.254--0.255 | +0.099-+0.098 | +0.128-+0.128 | -0.126--0.127 | -58.3--57.4 | -0.0--0.0 | 0.83-0.83 | 1.07-1.07 | 2.36-2.42 | 3.49-3.58 | 0.27-0.28 |
| soft-waves | 0.35-0.48 | -0.384--0.303 | -0.104--0.095 | +0.029-+0.028 | -0.354--0.275 | -4.6--3.9 | -9.4--8.6 | 0.51-0.50 | 0.79-0.79 | 2.37-3.01 | 3.48-4.44 | 0.54-0.58 |
| curly | 0.58-0.62 | -0.180--0.164 | +0.069-+0.067 | +0.118-+0.115 | -0.062--0.049 | -42.0--40.6 | -0.6--0.4 | 0.95-0.96 | 0.99-0.99 | 1.10-1.19 | 1.18-1.28 | 0.53-0.55 |
| chignon | 2.23-2.28 | +0.224-+0.233 | +0.250-+0.244 | +0.144-+0.140 | +0.368-+0.373 | -69.0--65.8 | +0.6-+1.2 | 1.36-1.39 | 1.14-1.15 | 4.79-4.64 | 5.06-4.91 | 0.10-0.10 |
| macro-braid | 0.38-0.37 | -0.355--0.357 | +0.013-+0.010 | +0.054-+0.051 | -0.301--0.306 | -28.8--26.7 | -4.3--4.3 | 0.80-0.82 | 0.90-0.91 | 1.48-1.54 | 1.86-1.94 | 0.49-0.50 |
| macro-curly | 1.23-1.18 | +0.039-+0.031 | +0.175-+0.167 | +0.127-+0.123 | +0.166-+0.154 | -67.3--63.6 | +0.0-+0.0 | 0.71-0.74 | 0.90-0.91 | 2.72-2.74 | 2.96-2.97 | 0.16-0.17 |
| macro-part | 0.77-0.77 | -0.129--0.125 | -0.098--0.107 | +0.049-+0.046 | -0.080--0.080 | +12.1-+15.1 | -3.2--3.0 | 0.86-0.88 | 0.92-0.93 | 4.37-4.25 | 5.84-5.69 | 0.61-0.58 |
| macro-end | 0.30-0.34 | -0.443--0.414 | -0.422--0.417 | -0.157--0.161 | -0.600--0.576 | +19.7-+20.7 | -61.7--61.7 | 0.87-0.88 | 0.98-0.98 | 1.75-2.15 | 2.35-2.87 | 0.10-0.13 |

## 6. Group means & group gap closure (unweighted; group ratios = ratio of group means)

| group | n | mean luma ref→v19 | contrast ref→v18→v19 (×) | dark<0.20 % ref→v18→v19 | bright>0.65 % ref→v18→v19 | edge × v18→v19 | HF × v18→v19 | luma overlap v18→v19 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.27018 | 0.39885 → 0.63→0.69 | 62.11425 → -43.5→-41.9 pp | 2.50225 → -2.4→-2.0 pp | 2.05→2.20 | 2.36→2.53 | 0.36→0.38 |
| macro | 4 | 0.33289 → 0.24625 | 0.48126 → 0.54→0.55 | 47.25925 → -16.0→-13.6 pp | 17.32425 → -17.3→-17.2 pp | 2.49→2.61 | 3.11→3.26 | 0.34→0.34 |
| all | 8 | 0.26226 → 0.25821 | 0.44006 → 0.58→0.62 | 54.68675 → -29.8→-27.8 pp | 9.91325 → -9.8→-9.6 pp | 2.28→2.41 | 2.73→2.89 | 0.35→0.36 |

Group closure deltas (v19 − v18; positive contrast-ratio / dark-gap / bright-gap / overlap = movement toward the reference):

| group | Δ contrast ratio | Δ contrast gap | Δ mean-luma gap | Δ p05 gap | Δ p95 gap | Δ dark gap pp | Δ bright gap pp | Δ sat ratio | Δ R/B ratio | Δ edge ratio | Δ HF ratio | Δ luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | +0.066 | +0.026 | -0.000 | -0.002 | +0.024 | +1.55 | +0.38 | +0.007 | -0.001 | +0.143 | +0.177 | +0.016 |
| macro | +0.011 | +0.005 | -0.004 | -0.004 | +0.002 | +2.42 | +0.08 | +0.017 | +0.008 | +0.122 | +0.142 | +0.006 |
| all | +0.036 | +0.016 | -0.002 | -0.003 | +0.013 | +1.98 | +0.23 | +0.013 | +0.004 | +0.132 | +0.160 | +0.011 |

## 7. What changed, what matches, what still differs (descriptive only)

The task-249 arc/end-targeted highlight + saturation calibration is **shader-only**; it targets the remaining reference gaps after round 51 (bright/highlight share, macro contrast), restores the wolf-cut parting/scalp band brightness, and nudges saturation. **The first pass (eeac85d7) overshot: hair-mask clip>0.90 23→77,584 px (0.318%), >0.95 35,419 px, lighting clip 1,941 px — rejected; the 3ff26bc8 highlight-rolloff hotfix bounds the peaks while keeping most of the contrast/bright gain (clip 3,222 px = 0.013%, >.95 42 px; lighting 70 px). After v19 hotfix:**

- **Contrast**: v19 all-board hair-ROI contrast is **0.33936→0.3961** (+16.7%) across the 52-frame contrast set; in reference calibration the group contrast ratio moved **all ×0.58→×0.62** (base ×0.63→×0.69, macro ×0.54→×0.55). The reference contrast gap is therefore **partly closed but NOT closed** — v19 contrast is still below the reference level (ratio < 1; all ≈0.58).
- **Shadows / dark share**: hair-ROI dark<0.20 share went **26.194→27.56% (+1.36 pp)**, dark<0.10 **2.353→2.652% (+0.30 pp)**; the dark-share gap vs the references moved **all -29.8→-27.8 pp** (base -43.5→-41.9, macro -16.0→-13.6) — deeper shadows move toward the reference dark share but the render still has far fewer dark pixels than the references.
- **Highlights / bright share**: bright>0.65 share went **2.437→3.757% (+1.32 pp)**; the bright-share gap vs references moved **all -9.8→-9.6 pp** (base -2.4→-2.0, macro -17.3→-17.2). Bright highlights are still far below the references (the highlight lift was bounded: modest gain only).
- **Clipping / black crush / softness (hotfix result)**: first pass (eeac85d7) hair-ROI clip>0.90 **23→77,584 px (0.318%)**, >0.95 **22→35,419 px (0.145%)**, composite >0.90 45→77,606, lighting clip 0→1,941 — **rejected as a plastic-hotspot/clipping risk**. **After the 3ff26bc8 rolloff hotfix: hair-ROI clip>0.90 23→3222 px (0.013% of hair-mask px), >0.95 22→42 px, composite >0.90 45→3244, lighting-diagnostic clip>0.90 →70.0 px** — bounded back to baseline scale (targets ≤0.06% / ≤0.015% / ≤500). dark-stroke primary `<0.10` **812→908** (within the ≤1.25× v18 guard = 1015), longest run **6→6 px** — the dark zigzag does not return as a band. No material clipping introduced in the hair mask after the hotfix; banding is not expected from the smooth tonal terms but is NOT proven absent by these statistics; clipping/black-crush/softness are checked with the guards (dark-stroke, scalp, fringe, face, DOF) and by eye; plastic hotspots are read from bright>0.65 share, clip counts and p99/p95. **Parting/scalp: `wolf-cut-macro-part` PARTIALLY improved by the hotfix — bright-pink 25,090→23,274 (-7.2% vs v18; within +20–25% of pre-task-246), mean luma 0.3657→0.4247 (+0.0590; first pass was +0.0856), skin_bright 6.42→24.05% — pink class restored and the brightness regression roughly halved, but mean luma is still above v18; cap tightened +0.09→+0.065; honest partial, not a clean restore.** **Face**: central-face box MAD mean 0.2416/255 (max 0.95), px>8 mean 0.3968% (max 1.0321%), max luma diff 83.2716/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.
- **Sat / R-B**: hair saturation in the 52-frame set **-0.17%**, R/B **-1.38%**; reference saturation ratio all **×0.83→×0.84**, R/B ratio **×0.95→×0.96** — saturation moves slightly further below the references (×0.86→×0.83) as the contrast lift desaturates a little; warm/cool balance R/B stays close (×0.98→×0.95).
- **Edge/HF**: hair edge/HF in the 52-frame set **×1.155/×1.152**; reference edge ratio all **×2.28→×2.41**, HF **×2.73→×2.89** — renders have even higher edge/HF than before relative to the (often soft-focus/compressed) references; not a quality score.
- **Luma distributions**: ROI 32-bin luminance-histogram overlap (vs reference) **all 0.35→0.36** (base 0.36→0.38, macro 0.34→0.34); distributions moved modestly toward the references where contrast/highlights changed; overlap is still low-to-moderate (the boards remain loose style pairs).
- **What still differs / matched (summary)**: references remain much higher-contrast, brighter in highlights, with deeper blacks in the subject/hair regions and busier/lighter full-frame backgrounds (see full-frame tables in metrics); our render is still a low-key studio look-dev image. Warm-cool R/B remains close; saturation slightly lower; edge/HF higher. **The gap is reduced in contrast/dark/bright movement where the bounded calibration acted, but it is NOT closed, and no perceptual claim is made.**

### task-249 claim check (descriptive, independent v19 numbers)

- **Bright / highlight gap**: bright>0.65 hair share 2.437→3.757% (+1.32 pp); bright-share gap vs references all -10→-10 pp (base -2.36→-1.98; macro -17.32→-17.23) and top-end p99 0.53374→0.63176. The bright gap moved only slightly; regardless of the movement it remains large (render highlights still far below the references).
- **Macro contrast gap**: macro contrast ratio ×0.539→×0.550; base ×0.628→×0.694; all ×0.579→×0.616. Macro contrast remains below the references (ratio < 1).
- **Wolf-cut scalp restore**: **Parting/scalp: `wolf-cut-macro-part` PARTIALLY improved by the hotfix — bright-pink 25,090→23,274 (-7.2% vs v18; within +20–25% of pre-task-246), mean luma 0.3657→0.4247 (+0.0590; first pass was +0.0856), skin_bright 6.42→24.05% — pink class restored and the brightness regression roughly halved, but mean luma is still above v18; cap tightened +0.09→+0.065; honest partial, not a clean restore.**
- **Saturation nudge**: hair saturation mean -0.17% (v18→v19), R/B -1.38%; saturation ratio vs refs all ×0.826→×0.839 (base ×0.861→×0.869, macro ×0.797→×0.814) — moved toward (still slightly below) the references.
- **Clipping / plastic hotspots**: first pass eeac85d7: hair-mask clip>0.90 23→77,584 px (0.318%), >0.95 35,419 px, lighting 0→1,941 px — rejected. **Hotfix 3ff26bc8: hair-mask clip>0.90 23→3222 px = 0.013% of 24.41M hair-mask px (target ≤0.06%), >0.95 22→42 px (0.0002%; target ≤0.015%), composite >0.90 45→3244, lighting-diagnostic clip>0.90 →70.0 px (target ≤500), p99 0.53374→0.63176, bright>0.65 2.437→3.757% — the hotspot/clipping regression is fixed while most contrast/bright gain is kept.**
- **Dark / black crush**: dark<0.10 2.353→2.652% (+0.30 pp), dark<0.20 26.194→27.56%; dark-stroke primary 812→908 (≤1.25× v18 guard), run 6→6 px.
- **Softness / banding**: low-frequency saturation variance +13.41% vs high-frequency +10.69% (patchiness 1.1585→1.178); edge/HF ×1.155/×1.152 — no low-frequency patch/banding signature in these statistics; banding is NOT proven absent by statistics (judge by eye); #4/#5/#7 remain Partial; 0/8; NOT photorealistic; #8 NOT met.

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

- **#8 remains "Not met"**: first objective reference comparison + v18→v19 gap closure attempted (8 boards, fixed manual ROIs, objective stats, gaps/ratios, group means); still NOT a calibrated match, no perceptual validation. **0/8 criteria met; NOT photorealistic.**
- Round 52 changes only the hair shader (task-249 arc/end-targeted highlights + wolf-cut scalp-band restore + saturation nudge, bounded by the 3ff26bc8 highlight-rolloff hotfix after the eeac85d7 first pass was rejected for clipping; task-246 contrast/DR retained); geometry, light rig, post, gallery and reference boards/photos/ROIs are unchanged. The v18 before-frames are in `v18/` (+30 committed round-51 v18 frames for side/detail/macro-braid/macro-end before numbers; `v18-v19-sheet.jpg`, same q91/q83, JPEG-domain source-change, not a post A/B).
- The comparison is descriptive and hypothesis-generating; it cannot rank or certify photorealism. The round-51 independent ROI choice (generator audit in `docs/hair-ribbons.md`) agrees on direction for the robust gaps; exact numbers differ with ROI choice.
- Still unresolved: matched-capture reference set, hair masks for both sides, ICC/colour-chart calibration, perceptual study, and the underlying render gaps (contrast/highlight dynamic range still below references; saturation slightly lower; edge sharpness; light rig/DOF differences inside the "reference" statistics).

## 11. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full look-dev v19 re-render (task-249 HOTFIX sources 3ff26bc8; v18 before-frames already in v18/ + round-51 v18 extra keys via /tmp/v18-extra):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v18-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only      # rehash docs/report, update provenance/summary/README
python3 tools/test_hair_lookdev.py                      # guards: contrast diagnostics, reference_calibration + gap closure, ROI boxes/counts/arithmetic, independent sips->BMP recompute, docs/rubric terms, determinism rerun
```

ROI boxes, per-board/group statistics and gap closure are in `metrics.json → reference_calibration` (`prior_v18`, `gap_closure`) and `metrics.json → contrast_diagnostics`; `summary.json` and `provenance.json` carry the compact closure + report/frame/reference hashes. Tests independently recompute ROI stats (luma/percentiles/contrast/R-B/saturation/warmth/edge/HF/dark/bright/hue spread) and luminance-histogram overlap for representative boards from the shipped reference + v18/ + frames/ JPEGs via sips→BMP, recompute contrast-diagnostic hair-band stats + histogram overlap for `chignon-macro-hairline`, and guard counts, box arithmetic, gaps/ratios, group means, closure arithmetic and ranges.
