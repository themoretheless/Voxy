# Hair studio look-dev v10 — long-wisp geometry evidence, wisp/hairline diagnostics, honest rubric (task-223, round 43)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 43 (v10) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-222** sources: a new **real-geometry long-wisp layer** of fine
> 8–28 mm curved strands (radius 0.045–0.13 mm, 3–6 segments, gentle curl/bend + gravity,
> lighter pigment/exposure, tapered tip, anchored on the hairline/temple, parting seam
> and crown/whorl bands, attached like stubble; no face/ear/neck) added to the round-42
> 60 strips/guide thinner ribbons and the round-41/40 task-216/213 stubble + scalp-shadow
> layers. It **adds `wisp_diagnostics`** (6 skin/hairline wisp-band proxy ROIs on the 2
> hairline macros + hairline/macro-part/crown coverage summary) on top of the existing
> **`strand_density` (19 macro frames), `scalp_coverage` (12 ROIs) and `dark_stroke`
> v9→v10 non-regression**; the 8 reference boards and 6 sheets are kept. Round-42 v9
> evidence is kept in `v9/`; `v9-v10-sheet.jpg` is a **JPEG-domain source-change
> before/after, not a post A/B** (same quality settings). Rubric:
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v10 (round 43)

- **Long-wisp geometry layer (task-222, source-only)**: ~1,800–2,800 fine curved wisp
  strands (8–28 mm; radius 0.045–0.13 mm; 3–6 segments; gentle curl/bend + gravity;
  lighter pigment/exposure; tapered tip; attached to the nearest guide root/scalp pose
  like stubble; bands: front hairline/temple, parting seam, crown/whorl; no face/ear/
  neck; bounded budget) integrated in the stubble/ribbon mesh + LOD/partition/bounds.
  **Outcome (measured below): hairline-macro ROI bright-pink and hair/stubble/wisp dark
  coverage are reported; wisp-band proxy shows how many dark marks/components appear on
  the forehead/temple/hairline-crossing bands. Long wisps are visible as individual
  fine strands in `macro-hairline`/parting/crown close-ups, but they remain sparse
  geometry strips — NOT a full fibre fringe; strand detail still Partial; 0/8.**
  See `docs/hair-ribbons.md` Round-43 section for the exact source change and the
  generator's own measurements.
- **NEW `wisp_diagnostics`** (v9→v10): 6 wisp-band proxy ROIs on the 2 hairline macros —
  skin-dominated **forehead** bands, **temple** bands (where long wisps crossing the
  hairline show as dark marks on pale skin) and the **hairline-crossing** bands; per ROI:
  bright-pink / broad skin_bright / dark_hair (luma<0.28) classes as `scalp_coverage`,
  plus **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal
  wisp run, mean luma — before decoded v9 in `v9/`, after decoded v10 in `frames/`.
  A coverage/count **proxy**, NOT a wisp count (hair fringe/stubble/occlusion contribute).
  Also `hairline_roi_cov`: bright-pink / broad-skin / dark hair-stubble-wisp coverage /
  mean luma for the hairline macros, macro-part, chignon-crown and crown macros.
- **Existing diagnostics re-baselined to v9**: `strand_density` (19 macro frames: hair-mask
  coverage %, hair luma/edge/HF/local contrast; composite whole-frame luma/edge/HF from
  decoded JPEGs for the 9 macro keys), `scalp_coverage` (12 ROIs; before decoded v9 in
  `v9/`, after decoded v10 in `frames/`) and `dark_stroke` (v9→v10 non-regression; v9 is
  the post-task-219 fixed baseline; v5 pre-fix 8,085 is history; longest-continuous-dark-
  run band metric).
- **v9 before-frames in `v9/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v9/frame_stats.json` (v9 hair-mask snapshot).
  `v9-v10-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v9→v10 primary-ROI dark<0.10 px
  1075→935 (+13.0% vs v9; v9 is the
  post-task-219 fixed baseline, far below the v5 pre-fix 8,085). Long wisps are thin
  light-exposed geometry; longest continuous dark run
  6→6 px — no new black band.
- **Hairline/parting/crown**: v9→v10 non-regression with focus on the hairline macros
  (bright-pink/skin may drop modestly; dark hair/stubble/wisp coverage may rise);
  macro-part/crown reported. Numbers in the scalp + wisp tables below.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred
  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) blur only
  the empty clear-colour gradient (no real backdrop); `macro-part`, `macro-crown`,
  `macro-hairline` and base head/backdrop views have a real backdrop. `macro-part`
  non-hair subject blur is 0–149 px (head/scalp essentially sharp); `macro-crown` is
  head-included (far head rim/torso defocused); **`macro-hairline` is head-included
  front hairline/temple: real backdrop defocused, face/forehead in focus (0 px subject
  blur)**.
- **History carried from corrected notes (rounds 37–42; unchanged)**: 6-sub-fibre braid
  **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px
  >8; still twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; long straight criss-cross strips remain essentially unchanged; displacement can
  reach ~1.38× amplitude); soft tip alpha **works** but recedes visible ends (coverage
  −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height);
  the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped
  v4→v5 frames do not show the claimed reduction and the dark core was **at least as dark/wide as v4**
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38) — superseded
  by the round-39 body-UV/eye-branch root-cause fix. Stubble baseline before task-213
  (round 37): 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter
  **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm
  radial) + 0.04–0.38 mm normal lift; crown/whorl **+2.8 smooth falloff 20–75 mm
  (≈0.84 at 55 mm)**; 2,157 scalp triangles / 0.03258 m². Task-216 cluster-bias/stubble
  fix (round 41), task-219 60-strip thinner ribbons (round 42), task-222 long-wisp
  geometry layer (round 43).
- **No new post parameters, no new lights/material controls, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–42.

## Wisp / hairline diagnostics (v9 → v10; task-222 long-wisp layer)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band: `chignon-hairline-forehead` (forehead, [520, 960, 1280, 1075]); `high-ponytail-hairline-forehead` (forehead, [500, 970, 1320, 1075]); `chignon-hairline-temple-right` (temple, [1220, 900, 1380, 1060]); `high-ponytail-hairline-temple-right` (temple, [1270, 950, 1380, 1075]); `chignon-hairline-crossing` (hairline-crossing, [600, 880, 1150, 980]); `high-ponytail-hairline-crossing` (hairline-crossing, [560, 880, 1300, 980]).
Classes as `scalp_coverage` (bright_pink / broad skin_bright / dark_hair luma<0.28);
**wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run.
**This is a dark-mark coverage/component proxy, NOT a wisp count** (hair fringe,
stubble and occlusion contribute). before = decoded v9 `v9/`, after = decoded v10
`frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v9→v10)**: v9→v10 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 11650→13013 (1363), wisp coverage 3.4079%→3.8066% (0.3987 pp), components 485→686 (201), longest horizontal wisp run 45→57 px, dark<0.28 1.6419%→1.7572% (0.1153 pp), bright-pink 96.4961%→96.1033% (-0.3928 pp), mean luma 0.6088→0.6061 (-0.0027); hairline macros: bright-pink mean 56.6%→55.2% (-1.4 pp), dark hair/stubble/wisp 23.0%→23.1% (+0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

| wisp-band ROI | group | px | wisp<0.40 px v9→v10 | wisp % v9→v10 | components v9→v10 | longest run px | dark<0.28 % v9→v10 | bright-pink % v9→v10 | mean luma v9→v10 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→578 (+0) | 0.6713→0.6713 (+0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.115 | 99.3264→99.3264 | 0.632→0.6319 |
| chignon-hairline-temple-right | temple | 25600 | 145→253 (+108) | 0.5664→0.9883 (+0.42 pp) | 32→54 (+22) | 4→6 | 0.0391→0.0508 | 99.4258→99.0117 | 0.5275→0.5253 |
| high-ponytail-hairline-temple-right | temple | 13750 | 0→14 (+14) | 0.0→0.1018 (+0.10 pp) | 0→1 (+1) | 0→1 | 0.0→0.0 | 100.0→99.8982 | 0.5097→0.5092 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 7826→8339 (+513) | 14.2291→15.1618 (+0.93 pp) | 233→303 (+70) | 45→57 | 7.1273→7.3218 | 85.48→84.5855 | 0.5738→0.568 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 2905→3633 (+728) | 3.9257→4.9095 (+0.98 pp) | 207→315 (+108) | 15→16 | 2.1176→2.5014 | 95.8541→94.8662 | 0.6104→0.6032 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 11650→13013 (+1363), coverage 3.4079%→3.8066% (+0.40 pp), components 485→686 (+201), dark<0.28 1.6419%→1.7572%, bright-pink 96.4961%→96.1033%, mean luma 0.6088→0.6061.
- **Forehead bands** (2 ROIs): wisp px 774→774 (+0), coverage 0.4461%→0.4461% (+0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0669%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391.
- **Temple bands** (2 ROIs): wisp px 145→267 (+122), coverage 0.3685%→0.6785% (+0.31 pp), components 32→55 (+23), dark<0.28 0.0254%→0.033%, bright-pink 99.6264%→99.3215%, mean luma 0.5213→0.5197.
- **Hairline-crossing bands** (2 ROIs): wisp px 10731→11972 (+1241), coverage 8.3186%→9.2806% (+0.96 pp), components 440→618 (+178), dark<0.28 4.2535%→4.5566%, bright-pink 91.431%→90.4829%, mean luma 0.5948→0.5882.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v9→v10 | dark hair/stubble/wisp % v9→v10 | mean luma v9→v10 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 57.68→56.76 | 22.67→22.84 | 0.4665→0.4614 |
| high-ponytail-macro-hairline | hairline | 55.44→53.62 | 23.35→23.29 | 0.451→0.4447 |
| chignon-macro-part | parting | 27.24→26.15 | 16.14→17.94 | 0.437→0.424 |
| braid-macro-part | parting | 32.73→30.37 | 9.57→11.85 | 0.438→0.4259 |
| chignon-crown | crown-parting-view | 32.02→32.4 | 11.13→11.78 | 0.4538→0.4442 |
| sleek-long-macro-crown | crown | 1.22→0.86 | 21.5→22.01 | 0.3956→0.3896 |
| bubble-ponytail-macro-crown | crown | 2.75→2.7 | 52.08→52.2 | 0.3164→0.3142 |

**Honest read (wisp layer)**: long wisps are present as real geometry and visible as
individual fine curved strands crossing the hairline in the hairline macros and as
longer fine strands in the parting/crown close-ups; the hairline-macro bright-pink/
dark coverage and wisp-band proxy above quantify the change. **But they remain sparse
geometry strips (not a full feathered baby-hair/fibre fringe)**: the lower front hairline
is still pinkish, the hairline silhouette is still fairly circular, stubble/fringe gaps
remain and the crown patch stays reduced-not-fixed. **Wisp/strand detail remains
Partial; NOT fixed; 0/8.** The wisp-band proxy counts dark marks/components, not wisps;
a rise can also come from fringe/stubble/occlusion — it is a coverage proxy only.

## Strand-density / coverage diagnostics (v9 → v10; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels / (1920×1080) × 100 (hair-only render vs flat
clear colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast). Before =
`v9/frame_stats.json` snapshot (from committed round-42 metrics); after = v10. Composite
= whole-frame `image_stats` on decoded JPEGs (before `v9/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 keys with v9 before-frames — includes backdrop/face.

**Measured verdict (v9→v10)**: v9→v10 over 19 macro frames: hair-mask coverage mean 40.43%→40.59% (+0.4% relative, +0.16 pp); hair-mask mean luma -0.0%, edge-energy ratio 1.006, HF ratio 1.006, 8x8 local-contrast ratio 1.004; composite whole-frame (9 keys with shipped v9 JPEGs): mean luma -0.2%, edge ratio 1.022, HF ratio 1.022. Per-view coverage: macro-braid 36.35%→36.36% (+0.0%); macro-crown 20.17%→20.41% (+1.2%); macro-end 37.39%→37.39% (+0.0%); macro-hairline 36.70%→37.19% (+1.3%); macro-part 57.15%→57.46% (+0.5%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v9→v10 | Δpp | hair mean luma v9→v10 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 15.8763→15.9041 | +0.028 | 0.2121→0.2122 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.3713→48.3713 | +0.000 | 0.2579→0.2579 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.0968→43.0969 | +0.000 | 0.2261→0.2261 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 35.8248→35.825 | +0.000 | 0.2949→0.2949 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.5837→38.5845 | +0.001 | 0.2987→0.2987 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 8.0828→8.0828 | +0.000 | 0.2042→0.2042 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-end | 33.1849→33.1849 | +0.000 | 0.2407→0.2407 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-end | 51.0844→51.0844 | +0.000 | 0.2091→0.2091 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 51.4531→51.4531 | +0.000 | 0.2475→0.2475 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.1229→43.1229 | +0.000 | 0.2734→0.2734 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-part | 48.5632→49.2565 | +0.693 | 0.2582→0.2584 | 1.009 | 1.008 | -0.25% | 1.025 | 1.025 |
| soft-waves-macro-part | 53.4618→53.4999 | +0.038 | 0.2776→0.2775 | 1.003 | 1.002 | -0.08% | 1.002 | 1.003 |
| curly-macro-part | 61.7439→62.1032 | +0.359 | 0.2765→0.276 | 1.008 | 1.008 | -0.50% | 1.015 | 1.014 |
| chignon-macro-part | 61.8668→62.2949 | +0.428 | 0.2565→0.2567 | 1.009 | 1.010 | -0.44% | 1.016 | 1.018 |
| wolf-cut-macro-part | 60.1345→60.1432 | +0.009 | 0.299→0.2987 | 1.002 | 1.002 | -0.07% | 1.001 | 1.002 |
| sleek-long-macro-crown | 19.8584→20.0502 | +0.192 | 0.2466→0.2483 | 1.025 | 1.024 | -0.12% | 1.032 | 1.032 |
| bubble-ponytail-macro-crown | 20.4905→20.7718 | +0.281 | 0.3219→0.3238 | 1.001 | 1.001 | -0.11% | 1.011 | 1.010 |
| chignon-macro-hairline | 40.7254→40.8062 | +0.081 | 0.3316→0.3285 | 1.035 | 1.036 | -0.54% | 1.039 | 1.040 |
| high-ponytail-macro-hairline | 32.6737→33.5745 | +0.901 | 0.3026→0.3024 | 1.018 | 1.015 | +0.00% | 1.060 | 1.057 |

**Macro totals (19 frames)**: hair-mask coverage **40.4315%→40.59%** (+0.4% relative, +0.16 pp); hair-mask mean luma 0.265→0.265 (-0.0%); hair edge-energy ratio **1.006**, HF ratio **1.006**, 8×8 local-contrast ratio 1.004. **Composite whole-frame** (9 keys): mean luma 0.2588→0.2582 (-0.24%), edge ratio 1.022, HF ratio 1.022.

**Honest read**: the long-wisp layer is small relative to the hair mass; hair-mask
coverage/luma/edge/HF and composite changes are reported above — see the numbers, not
assumed direction. Prior experience: global hair-mask edge/HF may stay flat even when
the generator's local Laplacian rises; higher edge/HF is not a quality score. Strand
detail remains Partial (flat ribbon strips + sparse wisp geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v9 → v10)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v9 JPEG in `v9/`, after = decoded v10 JPEG in
`frames/` (both JPEG-decoded; same decoder; no mixed raw/JPEG). **Task-222 context**:
long-wisp geometry layer only (band anchors: front hairline/temple, parting seam,
crown/whorl; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble);
60-strip ribbons and stubble/baby-hair/root-shadow unchanged; so pink/hairline/lower/
parting/crown are a non-regression check with a possible modest hairline pink drop /
dark-coverage rise from new wisps.

| key | group | ROI px | bright-pink px v9→v10 | bright-pink % v9→v10 | broad bright-skin % v9→v10 | mean luma v9→v10 | dark hair/stubble/wisp % v9→v10 | cover % v9→v10 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 1138→801 | 1.22→0.86 | 13.01→10.97 | 0.3956→0.3896 | 21.5→22.01 | 98.78→99.14 | 29.6% |
| bubble-ponytail-macro-crown | crown | 90200 | 2482→2438 | 2.75→2.7 | 7.11→5.99 | 0.3164→0.3142 | 52.08→52.2 | 97.25→97.3 | 1.8% |
| chignon-macro-part | parting | 68400 | 18631→17885 | 27.24→26.15 | 26.29→21.68 | 0.437→0.424 | 16.14→17.94 | 72.76→73.85 | 4.0% |
| braid-macro-part | parting | 64600 | 21144→19620 | 32.73→30.37 | 14.34→12.49 | 0.438→0.4259 | 9.57→11.85 | 67.27000000000001→69.63 | 7.2% |
| chignon-crown | crown-parting-view | 28600 | 9159→9265 | 32.02→32.4 | 30.39→25.47 | 0.4538→0.4442 | 11.13→11.78 | 67.97999999999999→67.6 | -1.2% |
| chignon-macro-hairline | hairline | 238000 | 137273→135096 | 57.68→56.76 | 44.55→42.76 | 0.4665→0.4614 | 22.67→22.84 | 42.32→43.24 | 1.6% |
| high-ponytail-macro-hairline | hairline | 289000 | 160223→154951 | 55.44→53.62 | 40.88→38.06 | 0.451→0.4447 | 23.35→23.29 | 44.56→46.38 | 3.3% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 9328→8643 | 32.39→30.01 | 21.43→16.94 | 0.4278→0.4137 | 17.59→19.68 | 67.61→69.99 | 7.3% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 10552→9728 | 39.67→36.57 | 15.26→13.08 | 0.4454→0.4315 | 8.45→10.92 | 60.33→63.43 | 7.8% |
| soft-waves-macro-part | parting | 78376 | 8344→7705 | 10.65→9.83 | 1.67→1.32 | 0.2981→0.2952 | 52.17→53.26 | 89.35→90.17 | 7.7% |
| wolf-cut-macro-part | parting | 78376 | 16804→16760 | 21.44→21.38 | 3.02→2.94 | 0.3392→0.3389 | 29.65→29.75 | 78.56→78.62 | 0.3% |
| curly-macro-part | parting | 78376 | 8746→9211 | 11.16→11.75 | 10.05→7.73 | 0.3324→0.3259 | 47.08→47.97 | 88.84→88.25 | -5.3% |

**Crown-macro (2 keys)**: bright-pink px 3620→3239 (+10.5% reduction); bright-pink 1.9695%→1.7622%; broad bright-skin 10.117%→8.5294% (+15.7%); mean luma 0.356→0.3519 (+1.2%); dark hair/stubble/wisp 36.5049%→36.8237%; cover 98.0305%→98.2378%.

**Hairline macros (2 keys)**: bright-pink px 297496→290047 (+2.5% reduction); bright-pink 56.4509%→55.0374%; broad bright-skin 42.5343%→40.1841% (+5.5%); mean luma 0.4588→0.453 (+1.2%); dark hair/stubble/wisp 23.0406%→23.0871%; cover 43.5491%→44.9626%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 19880→18371 (+7.6% reduction); bright-pink 35.8845%→33.1606%; broad bright-skin 18.4675%→15.0884% (+18.3%); mean luma 0.4366→0.4226 (+3.2%); dark hair/stubble/wisp 13.2004%→15.4729%; cover 64.1155%→66.8394%.

**Primary (9 keys)**: bright-pink px 369930→358427 (+3.1% reduction); bright-pink 39.8717%→38.6319%; broad bright-skin 31.14%→28.6688% (+7.9%); mean luma 0.4257→0.4166 (+2.1%); dark hair/stubble/wisp 23.3062%→23.8427%; cover 60.1283%→61.3681%.

**All 12 ROIs**: bright-pink px 403824→392103 (+2.9% reduction); bright-pink 34.7248%→33.7169%; broad bright-skin 25.8374%→23.6806% (+8.3%); mean luma 0.4001→0.3924 (+1.9%); dark hair/stubble/wisp 27.2812%→27.849%; cover 65.2752%→66.2831%.

**Measured verdict (v9→v10)**: crown-macro bright-pink px 3620->3239 (10.5% lower); hairline-macro bright-pink 297496->290047 (2.5% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 56.5%->55.0% of ROI, mean luma 0.4588->0.4530, dark hair/stubble 23.0%->23.1%); front-hairline/lower-part: chignon-lower 32.4%->30.0% (+7.3%), braid-lower 39.7%->36.6% (+7.8%); parting/crown-view: chignon-macro-part 27.2%->26.1% (+4.0%), braid-macro-part 32.7%->30.4% (+7.2%), chignon-crown 32.0%->32.4% (-1.2%); all 12 ROIs 403824->392103 (+2.9%). chignon-crown px 9159->9265 (+1.2% — essentially unchanged; luma 0.3560->0.3519, dark 36.5%->36.8%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. **PRIMARY
`pink_bright`** is the bright-pink/skin class (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 &
luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class. The
`dark_hair` class now includes long-wisp pixels (luma<0.28) as well as stubble/rootlets;
the wisp-band proxy above separates wisp-band marks on skin. **Hairline/parting:
reduced, not fixed**; lower front hairline still pinkish; crown reduced-not-fixed.

## Dark-stroke stability diagnostics (v9 → v10; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) brought the decoded-JPEG primary-ROI dark<0.10 count
8,085→968 (−88.0%, round 39); round 40 kept it 968→1,035 (v6→v7, +6.9%, longest run
5→7 px); round 41 kept it 1,035→1,156 (v7→v8, +11.7%, run 7→6 px); round 42 kept it
1,156→1,075 (v8→v9, −7.0%, run 6→6 px); round 43 re-checks v9→v10 (before = v9 post-fix
baseline; after = v10).

Primary ROI totals: <0.10 **1075→935** (+13.0% vs v9), <0.12 2177→1980, <0.20 7715→7965, mean luma 0.4404→0.4283; longest continuous dark run 6→6 px.

| key | primary | <0.10 v9→v10 | <0.12 v9→v10 | <0.20 v9→v10 | mean luma v9→v10 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 887→775 | 1651→1482 | 4783→4875 | 0.437→0.424 | 6→6 |
| braid-macro-part | yes | 133→120 | 334→326 | 1887→2087 | 0.438→0.4259 | 3→2 |
| chignon-crown | yes | 55→40 | 192→172 | 1045→1003 | 0.4538→0.4442 | 4→3 |
| soft-waves-macro-part | no | 46→34 | 151→162 | 11328→11462 | 0.2981→0.2952 | 2→1 |
| wolf-cut-macro-part | no | 25→23 | 59→59 | 1429→1436 | 0.3392→0.3389 | 2→2 |
| curly-macro-part | no | 152→138 | 452→437 | 14669→14736 | 0.3324→0.3259 | 3→3 |

**Measured verdict (v9→v10)**: dark-stroke remains gone/stable after the task-222 long-wisp geometry layer change: v9->v10 primary-ROI dark<0.10 px 1075->935 (-13.0% vs v9; v9 is already the post-task-219 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7715->7965; mean luma 0.4404->0.4283.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp dashes. Long wisps can add dark pixels in the parting ROI;
the **no new black band** check is the run length, not only the count. The dark zigzag
remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v10)

`chignon-macro-hairline` and `high-ponytail-macro-hairline`: head-included front
hairline/temple close-up at 24°, camera ~0.35 m; `hairline-contact-sheet.jpg` shows both.
They expose the front hairline, temples, upper forehead and hairline silhouette at close
range. Round 43 adds the long-wisp geometry layer: fine curved strands crossing the
hairline can now be seen individually in these frames (and in the parting/crown macros);
see the wisp-band proxy and hairline coverage tables above for the measured change. The
layer remains sparse and stylised — baby hair wisps and long wisps are not a full
feathered fringe; the lower front hairline
is still pinkish; hairline outline still fairly circular; temples/forehead remain smooth
mannequin skin.

## What is here

- `frames/<preset>-<view>.jpg` — **69 v10 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v10 pairs (back, closeup).
- `v9/<preset>-<view>.jpg` — 20 round-42 v9 flat frames (task-219 sources, q91) plus 8
  v9 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v9/frame_stats.json`** (v9 hair-mask counts/stats snapshot from committed round-42
  metrics); `v9-v10-sheet.jpg` = round-42 v9 vs round-43 v10 pairs (JPEG-domain
  source-change; same q91/q83; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v10 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v10 A/B, v9→v10
  source-change, `wisp_diagnostics` (6 wisp-band proxy ROIs + hairline/macro-part/crown
  coverage), `strand_density` (19 macro frames: coverage %, hair & composite luma/edge/HF),
  `dark_stroke` (v9→v10 non-regression), `scalp_coverage` (12 ROIs), aggregates, DOF
  proof, bloom/halation, determinism, post params, face path + skin verification,
  reference records. `summary.json`, `provenance.json`, `README.md`, `logs/`.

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
macro-braid/end hair-only.

Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v10** over the 20 flat pairs: mean hair-mask luma shift **+0.45%**,
  edge ratio **1.066**, HF ratio **1.063** (grain + bloom + tone;
  no sharpening or added structure).
- **v9 → v10** (round-42 v9 JPEG evidence on task-219 sources vs round-43 v10 on task-222
  sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.13%**, hair edge ratio **0.971**, HF ratio
  **0.984**, hair mean abs diff 3.02/255 (range
  2.32–3.79); background mean abs diff
  0.48/255, background edge ratio 1.955, HF ratio
  1.616. Deltas include the task-222 long-wisp
  geometry layer; they are not evidence that v10 post is better. Background caveat:
  the v9 defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1490644
  pixels/frame blurred on average; 552053 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 199780; macro-part
  non-hair subject blur range [0, 188] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v10 frames (Rec.709, 0..1):

- mean luma 0.183–0.438 (aggregate 0.278)
- edge energy 0.0293–0.0740 (aggregate 0.0456)
- high-frequency energy 0.0214–0.0508 (aggregate 0.0319)
- 8x8 local contrast 0.0355–0.0736 (aggregate 0.0502)
- macro+crown+hairline frames (19): hair pixels mean 841675; mean luma 0.265; edge 0.0485; HF 0.0332
- crown macro (2): hair pixels mean 423242; mean luma 0.286; edge 0.0653

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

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
1x depth pass active): flat identical = **True**, v10 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)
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
- Round-43 lookdev was built on the FROZEN task-222 sources (see provenance for hashes:
  hair_scalp.rs 1af575d2… (long-wisp layer lives in `ScalpStubble.wisps`; no separate hair_wisps.rs),
  hair_ribbons.rs ab6b7fbc…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md d1a491ae… — includes the round-36…43 addenda).
  The full 46-preset gallery rebuild is task-222's own evidence; this directory is the
  selected studio look-dev refresh. task-222 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **38.73 MiB** (40,615,122 bytes; budget
  37–40 MiB, task-223 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-42 `v9/` evidence is q91 base/q83 macro, so the
  v9→v10 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-43 long wisps are sparse
  geometry strips and cannot make the geometry, optics or head photographic.
- **Wisp/strand detail: modest, still partial.** Long 8–28 mm wisps are real geometry and
  visible as individual fine strands in hairline/parting/crown macros, but remain sparse
  and strip-like; the hairline silhouette stays fairly circular, lower front hairline
  still pinkish, crown reduced-not-fixed; 60-strip ribbons still flat strips/rope bundle.
- **Hairline/parting/crown**: see scalp + wisp tables; hairline pink/dark coverage +
  wisp-band proxy quantify the change; the proxy counts dark marks, not wisps; hair fringe/
  stubble/occlusion contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros blur only the
  clear-colour gradient; macro-part head/scalp essentially sharp (0–149 px); crown macro
  is head-included (far head rim/torso defocused); hairline macro is head-included front
  hairline/temple: backdrop defocused, face/forehead in focus (0 px subject blur).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–42.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, strand striping, pale tips, fringe roots,
  the still-visible pink band of scalp with dashes over it, remaining crown patches
  (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and mannequin skin. The
  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch
  artifact, not hair — is fixed by task-210 (v9→v10 non-regression above); a faint tonal
  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the
  tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
