# Hair studio look-dev v9 — 60-strip strand-density evidence, coverage diagnostics, honest rubric (task-220, round 42)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 42 (v9) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-219** sources: **60 ribbon strips per guide (was 48; all 60 followers
> sampled), each strip thinner (0.848x width; STRAND_WIDTH 1.06; total strip width 1.06x) with footprint/alpha/exposure formulas unchanged and shadow slightly strengthened so
> total coverage stays comparable while ~25% more distinct sub-fibres contribute**;
> hair guide topology/stubble/baby-hair/root-shadow are unchanged from round 41 (the
> task-216 hairline/seam/stubble fix and task-210 body-skin dark-zigzag fix are
> retained). It **adds objective `strand_density` diagnostics** for the 19 macro frames
> (hair-mask coverage %, hair-mask luma/edge/HF/local contrast; whole-frame composite
> luma/edge/HF from decoded JPEGs) on top of the existing **`scalp_coverage` (12 fixed
> ROIs) and `dark_stroke` v8→v9 non-regression**; the 8 reference boards and 6 sheets
> are kept. Round-41 v8 evidence is kept in `v8/`; `v8-v9-sheet.jpg` is a **JPEG-domain
> source-change before/after, not a post A/B** (same quality settings). Rubric:
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v9 (round 42)

- **60 strips/guide, thinner ribbons (task-219, source-only)**: `STRIPS` 48→60 (all 60
  followers/guide now sampled), strip width 0.848× (STRAND_WIDTH 1.06; total 1.06×), footprint/alpha/exposure unchanged, shadow slightly strengthened
  retuned to keep hair mass comparable; guide topology 469×21 unchanged, no new
  controls/schema/presets, no physics change. **Outcome (measured below): hair-mask
  coverage/luma are essentially unchanged (+0.6%/+0.6%); our hair-mask edge/HF are flat
  to slightly lower (ratios 0.998/0.996) and composite is ~1.000; the generator reports
  a modest/subtle visual increase in fine longitudinal striations (their Laplacian
  +0.4–1.4% on chignon/curly/soft-waves, braid flat). Still ribbon strips, not true
  fibres; braid still a bundled rope; tips/braid/flyaway/hairline/parting/crown status
  materially unchanged from round 41; still 0/8.**
  See `docs/hair-ribbons.md` Round-42 section for the exact source change and the
  generator's own measurements.
- **NEW `strand_density` diagnostics** (v8→v9): 19 macro frames (5 macro-braid + 5
  macro-end + 5 macro-part + 2 crown + 2 hairline). Per frame: **hair-mask coverage %**
  = hair-mask pixels / (1920×1080) × 100; **hair-mask** mean luma / edge energy / HF
  energy / 8×8 local contrast (raw-render hair-mask region stats, same domain both
  sides); **composite** whole-frame luma / edge / HF from the decoded JPEGs for the 9
  macro keys whose v8 before-frames are kept (5 macro-part + 2 crown + 2 hairline).
  before = v8 snapshot (`v8/frame_stats.json`, copied from the
  committed round-41 metrics: hair_pixels + raw hair-mask stats) + decoded `v8/` JPEG;
  after = v9 hair-mask counts/stats + decoded `frames/` JPEG. Composite includes
  backdrop/face; descriptive only, not a quality score.
- **Existing diagnostics re-baselined to v8**: `scalp_coverage` (12 fixed ROIs: 2 crown
  + 2 hairline + 5 macro-part + chignon-crown + 2 lower-part; pink_bright/skin_bright/
  dark_hair/%/luma; before decoded v8 in `v8/`, after decoded v9 in `frames/`) and
  `dark_stroke` (v8→v9 non-regression; v8 is the post-task-216 fixed baseline; the v5
  pre-fix 8,085 is history; longest-continuous-dark-run band metric).
- **v8 before-frames in `v8/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v8/frame_stats.json` (v8 hair-mask snapshot).
  `v8-v9-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v8→v9 primary-ROI dark<0.10 px
  1156→1075 (+7.0% vs v8; v8 is the
  post-task-216 fixed baseline, far below the v5 pre-fix 8,085). Thinner ribbons/more
  strips change per-strip coverage but not the body-skin dark-zigzag fix; no
  reintroduction (longest continuous dark run
  6→6 px).
- **Hairline/parting/crown status carried from round 41** (no new stubble/shadow change):
  lower-front bands + parting bright-pink materially reduced; hairline-macro ROI
  bright-pink essentially unchanged; baby-hair wisps subtle; lower front hairline still
  pinkish; crown reduced-not-fixed. See scalp table below.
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
- **History carried from corrected notes (rounds 37–41; unchanged)**: 6-sub-fibre braid
  **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px
  >8; still twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; long straight criss-cross strips remain essentially unchanged; displacement can
  reach ~1.38× amplitude); soft tip alpha **works** but recedes visible ends (coverage
  −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height);
  the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped
  v4→v5 frames do not show the claimed reduction and the dark core was **at least as dark/wide as v4**
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778;
  verifier38) — superseded by the round-39 body-UV/eye-branch root-cause fix. Stubble
  baseline before task-213 (round 37): 5,600 clustered stubs in 1–3-stub clusters;
  tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis**
  mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift; crown/whorl **+2.8 smooth
  falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles / 0.03258 m². Task-213
  raised crown/whorl priority, task-216 fixed the cluster bias / denser seam+front
  stubble / baby-hair wisps / extended hairline shadow, task-219 is the 60-strip
  thinner-ribbon change (round 42).
- **No new post parameters, no new lights/material controls, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–41.

## Strand-density / coverage diagnostics (v8 → v9; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels / (1920×1080) × 100 (hair-only render vs flat
clear colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy = mean |Δluma| over right/down
neighbours; HF energy = mean |luma − 3×3 mean|; 8×8 local contrast). Before =
`v8/frame_stats.json` snapshot (from committed round-41 metrics); after = v9. Composite
= whole-frame `image_stats` on decoded JPEGs (before `v8/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 keys with v8 before-frames — includes backdrop/face.

**Measured verdict (v8→v9)**: v8→v9 over 19 macro frames: hair-mask coverage mean 40.20%→40.43% (+0.6% relative, +0.23 pp); hair-mask mean luma +0.6%, edge-energy ratio 0.998, HF ratio 0.996, 8x8 local-contrast ratio 0.985; composite whole-frame (9 keys with shipped v8 JPEGs): mean luma +0.1%, edge ratio 1.000, HF ratio 0.999. Per-view coverage: macro-braid 36.23%→36.35% (+0.3%); macro-crown 20.06%→20.17% (+0.6%); macro-end 37.02%→37.39% (+1.0%); macro-hairline 36.56%→36.70% (+0.4%); macro-part 56.88%→57.15% (+0.5%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v8→v9 | Δpp | hair mean luma v8→v9 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 15.7937→15.8763 | +0.083 | 0.21→0.2121 | 0.991 | 0.989 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.3262→48.3713 | +0.045 | 0.2563→0.2579 | 0.999 | 0.996 | n/a | n/a | n/a |
| curly-macro-braid | 43.0325→43.0968 | +0.064 | 0.2241→0.2261 | 1.003 | 1.002 | n/a | n/a | n/a |
| chignon-macro-braid | 35.5852→35.8248 | +0.240 | 0.2938→0.2949 | 1.004 | 1.005 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.4241→38.5837 | +0.160 | 0.298→0.2987 | 1.009 | 1.011 | n/a | n/a | n/a |
| braid-macro-end | 8.1483→8.0828 | -0.066 | 0.2013→0.2042 | 0.985 | 0.982 | n/a | n/a | n/a |
| soft-waves-macro-end | 32.634→33.1849 | +0.551 | 0.2368→0.2407 | 0.971 | 0.969 | n/a | n/a | n/a |
| curly-macro-end | 50.667→51.0844 | +0.417 | 0.2069→0.2091 | 1.006 | 1.005 | n/a | n/a | n/a |
| chignon-macro-end | 50.9441→51.4531 | +0.509 | 0.2459→0.2475 | 1.015 | 1.009 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.7235→43.1229 | +0.400 | 0.2723→0.2734 | 1.010 | 1.012 | n/a | n/a | n/a |
| braid-macro-part | 48.1375→48.5632 | +0.426 | 0.255→0.2582 | 0.991 | 0.987 | +0.25% | 0.995 | 0.993 |
| soft-waves-macro-part | 53.2588→53.4618 | +0.203 | 0.277→0.2776 | 1.004 | 1.001 | +0.28% | 1.004 | 1.004 |
| curly-macro-part | 61.4483→61.7439 | +0.296 | 0.2763→0.2765 | 0.997 | 0.993 | -0.08% | 0.995 | 0.995 |
| chignon-macro-part | 61.6618→61.8668 | +0.205 | 0.2555→0.2565 | 0.990 | 0.986 | +0.08% | 0.993 | 0.990 |
| wolf-cut-macro-part | 59.8691→60.1345 | +0.265 | 0.2983→0.299 | 1.008 | 1.004 | +0.37% | 1.013 | 1.010 |
| sleek-long-macro-crown | 19.7207→19.8584 | +0.138 | 0.2443→0.2466 | 1.003 | 1.003 | +0.04% | 1.006 | 1.009 |
| bubble-ponytail-macro-crown | 20.3919→20.4905 | +0.099 | 0.3209→0.3219 | 0.995 | 0.994 | +0.04% | 1.000 | 1.001 |
| chignon-macro-hairline | 40.6888→40.7254 | +0.037 | 0.3316→0.3316 | 0.999 | 0.997 | +0.00% | 0.996 | 0.995 |
| high-ponytail-macro-hairline | 32.4292→32.6737 | +0.244 | 0.3014→0.3026 | 0.989 | 0.986 | -0.04% | 0.994 | 0.993 |

**Macro totals (19 frames)**: hair-mask coverage **40.2045%→40.4315%** (+0.6% relative, +0.23 pp); hair-mask mean luma 0.2635→0.265 (+0.6%); hair edge-energy ratio **0.998**, HF ratio **0.996**, 8×8 local-contrast ratio 0.985. **Composite whole-frame** (9 keys with shipped v8 JPEGs): mean luma 0.2585→0.2588 (+0.10%), edge ratio 1.000, HF ratio 0.999.

**Honest read**: the 60-strip thinner-ribbon change keeps hair-mask coverage/luma in the
same range (+0.6%/+0.6%) and **does not measurably raise our global hair-mask edge/HF**
(ratios 0.998/0.996; 8×8 local contrast 0.985); composite changes are ~1.000 (backdrop/
face dominate). The generator's own A/B reports a modest/subtle visual increase in fine
longitudinal striations (their Laplacian +0.4–1.4% on chignon/curly/soft-waves, braid
flat) and our macro frames show more, finer strip edges — but **this does NOT make the
hair photoreal**: strips remain flat ribbons, the braid still reads as a bundled rope,
painted highlights/gaps persist, and tip/braid/flyaway/hairline/parting/crown status is
materially unchanged. A higher edge/HF number would not be a quality score either
(grain + more boundaries also affect it). No strand count is claimed (coverage is a
pixel-mask proxy only).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v8 → v9)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v8 JPEG in `v8/`, after = decoded v9 JPEG in
`frames/` (both JPEG-decoded; same decoder; no mixed raw/JPEG). **Task-219 context**: no new stubble/
shadow/baby-hair change; 60 strips/guide + thinner ribbons (0.848×; total 1.06×) + shadow slightly strengthened; alpha/exposure formulas unchanged
only (guide topology/stubble unchanged), so pink/hairline/lower/parting/crown are a
non-regression check (ideally improves via denser coverage).

| key | group | ROI px | bright-pink px v8→v9 | bright-pink % v8→v9 | broad bright-skin % v8→v9 | mean luma v8→v9 | dark hair/stubble % v8→v9 | cover % v8→v9 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 1433→1138 | 1.53→1.22 | 13.77→13.01 | 0.3943→0.3956 | 22.09→21.5 | 98.47→98.78 | 20.6% |
| bubble-ponytail-macro-crown | crown | 90200 | 2665→2482 | 2.95→2.75 | 7.55→7.11 | 0.3156→0.3164 | 52.42→52.08 | 97.05→97.25 | 6.9% |
| chignon-macro-part | parting | 68400 | 21419→18631 | 31.31→27.24 | 29.46→26.29 | 0.439→0.437 | 16.2→16.14 | 68.69→72.76 | 13.0% |
| braid-macro-part | parting | 64600 | 23560→21144 | 36.47→32.73 | 17.28→14.34 | 0.4381→0.438 | 10.98→9.57 | 63.53→67.27000000000001 | 10.3% |
| chignon-crown | crown-parting-view | 28600 | 11063→9159 | 38.68→32.02 | 32.63→30.39 | 0.4571→0.4538 | 11.29→11.13 | 61.32→67.97999999999999 | 17.2% |
| chignon-macro-hairline | hairline | 238000 | 137485→137273 | 57.77→57.68 | 45.38→44.55 | 0.4678→0.4665 | 22.66→22.67 | 42.23→42.32 | 0.2% |
| high-ponytail-macro-hairline | hairline | 289000 | 161394→160223 | 55.85→55.44 | 41.96→40.88 | 0.4519→0.451 | 23.44→23.35 | 44.15→44.56 | 0.7% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 10737→9328 | 37.28→32.39 | 25.27→21.43 | 0.43→0.4278 | 17.82→17.59 | 62.72→67.61 | 13.1% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 11149→10552 | 41.91→39.67 | 18.97→15.26 | 0.4459→0.4454 | 9.97→8.45 | 58.09→60.33 | 5.4% |
| soft-waves-macro-part | parting | 78376 | 9099→8344 | 11.61→10.65 | 2.54→1.67 | 0.2998→0.2981 | 52.31→52.17 | 88.39→89.35 | 8.3% |
| wolf-cut-macro-part | parting | 78376 | 16950→16804 | 21.63→21.44 | 3.44→3.02 | 0.339→0.3392 | 30.8→29.65 | 78.37→78.56 | 0.9% |
| curly-macro-part | parting | 78376 | 11164→8746 | 14.24→11.16 | 11.95→10.05 | 0.3363→0.3324 | 46.83→47.08 | 85.76→88.84 | 21.7% |

**Crown-macro (2 keys)**: bright-pink px 4098→3620 (+11.7% reduction); bright-pink 2.2296%→1.9695%; broad bright-skin 10.7176%→10.117% (+5.6%); mean luma 0.355→0.356 (-0.3%); dark hair/stubble 36.9782%→36.5049%; cover 97.7704%→98.0305%.

**Hairline macros (2 keys)**: bright-pink px 298879→297496 (+0.5% reduction); bright-pink 56.7133%→56.4509%; broad bright-skin 43.5055%→42.5343% (+2.2%); mean luma 0.4599→0.4588 (+0.2%); dark hair/stubble 23.088%→23.0406%; cover 43.2867%→43.5491%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 21886→19880 (+9.2% reduction); bright-pink 39.5054%→35.8845%; broad bright-skin 22.2437%→18.4675% (+17.0%); mean luma 0.438→0.4366 (+0.3%); dark hair/stubble 14.0523%→13.2004%; cover 60.4946%→64.1155%.

**Primary (9 keys)**: bright-pink px 380905→369930 (+2.9% reduction); bright-pink 41.0546%→39.8717%; broad bright-skin 32.544%→31.14% (+4.3%); mean luma 0.4266→0.4257 (+0.2%); dark hair/stubble 23.5854%→23.3062%; cover 58.9454%→60.1283%.

**All 12 ROIs**: bright-pink px 418118→403824 (+3.4% reduction); bright-pink 35.9539%→34.7248%; broad bright-skin 27.1724%→25.8374% (+4.9%); mean luma 0.4012→0.4001 (+0.3%); dark hair/stubble 27.5739%→27.2812%; cover 64.0461%→65.2752%.

**Measured verdict (v8→v9)**: crown-macro bright-pink px 4098->3620 (11.7% lower); hairline-macro bright-pink 298879->297496 (0.5% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 56.7%->56.5% of ROI, mean luma 0.4599->0.4588, dark hair/stubble 23.1%->23.0%); front-hairline/lower-part: chignon-lower 37.3%->32.4% (+13.1%), braid-lower 41.9%->39.7% (+5.4%); parting/crown-view: chignon-macro-part 31.3%->27.2% (+13.0%), braid-macro-part 36.5%->32.7% (+10.3%), chignon-crown 38.7%->32.0% (+17.2%); all 12 ROIs 418118->403824 (+3.4%)..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
bright-pink class is a coverage proxy, not a skin segmentation; the broad `skin_bright`
class also catches bright hair highlights. **Hairline macros** remain essentially
unchanged (forehead-dominated ROI + localised/soft shadow); the material drops are in
the lower-front bands [lower bands of the chignon/braid macro-part ROIs] and parting;
crown reduced, not fixed; lower front hairline still pinkish; baby hair wisps (short
fine curved hairs) are subtle.

## Dark-stroke stability diagnostics (v8 → v9; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) brought the decoded-JPEG primary-ROI dark<0.10 count
8,085→968 (−88.0%, round 39); round 40 kept it 968→1,035 (v6→v7, +6.9%, longest run
5→7 px); round 41 kept it 1,035→1,156 (v7→v8, +11.7%, longest run 7→6 px); round 42
re-checks v8→v9 (before = v8 post-fix baseline; after = v9).

Primary ROI totals: <0.10 **1156→1075** (+7.0% vs v8), <0.12 2379→2177, <0.20 8760→7715, mean luma 0.4418→0.4404; longest continuous dark run 6→6 px.

| key | primary | <0.10 v8→v9 | <0.12 v8→v9 | <0.20 v8→v9 | mean luma v8→v9 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 928→887 | 1725→1651 | 5066→4783 | 0.439→0.437 | 6→6 |
| braid-macro-part | yes | 177→133 | 459→334 | 2571→1887 | 0.4381→0.438 | 2→3 |
| chignon-crown | yes | 51→55 | 195→192 | 1123→1045 | 0.4571→0.4538 | 4→4 |
| soft-waves-macro-part | no | 58→46 | 181→151 | 11661→11328 | 0.2998→0.2981 | 2→2 |
| wolf-cut-macro-part | no | 18→25 | 55→59 | 1562→1429 | 0.339→0.3392 | 2→2 |
| curly-macro-part | no | 180→152 | 561→452 | 14865→14669 | 0.3363→0.3324 | 2→3 |

**Measured verdict (v8→v9)**: dark-stroke remains gone/stable after the task-219 60-strips/guide thinner-ribbon change: v8->v9 primary-ROI dark<0.10 px 1156->1075 (-7.0% vs v8; v8 is already the post-task-216 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 8760->7715; mean luma 0.4418->0.4404.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble dashes / rootlet pixels. Thinner strips can change the dark
pixel count; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v9)

`chignon-macro-hairline` and `high-ponytail-macro-hairline`: head-included front
hairline/temple close-up at 24°, camera ~0.35 m, framed on the front hairline/upper-
forehead/temple box; `hairline-contact-sheet.jpg` shows both. They expose the front
hairline, temples, upper forehead and hairline silhouette at close range: baby hair
wisps (task-216) are present as fine short curved dark hairs along the hairline/temple
but remain subtle/sparse and read as short dashes/wisps rather than a full feathered
fringe. Hairline-macro bright-pink was essentially unchanged in round 41 (2.4% lower;
chignon flat, high-ponytail −4.3%); the material pink drops are in the lower-front
bands and parting. Round 42 adds no new hairline geometry; v9 hairline pink is
re-measured above. The lower front hairline is still pinkish; hairline outline still
fairly circular; temples/forehead remain smooth mannequin skin.

## What is here

- `frames/<preset>-<view>.jpg` — **69 v9 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v9 pairs (back, closeup).
- `v8/<preset>-<view>.jpg` — 20 round-41 v8 flat frames (task-216 sources, q91) plus 8
  v8 scalp/dark-stroke diagnostic frames (sleek-long-macro-crown,
  bubble-ponytail-macro-crown, chignon-macro-part, braid-macro-part, chignon-crown,
  soft-waves-macro-part, wolf-cut-macro-part, curly-macro-part) plus **2 hairline-macro
  before-frames**; plus **`v8/frame_stats.json`** (v8 hair-mask counts/stats snapshot
  from committed round-41 metrics, used for strand-density before values);
  `v8-v9-sheet.jpg` = round-41 v8 vs round-42 v9 pairs (JPEG-domain source-change;
  same q91/q83; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v9 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v9 A/B, v8→v9
  source-change, `strand_density` (19 macro frames: coverage %, hair & composite
  luma/edge/HF), `dark_stroke` (v8→v9 non-regression), `scalp_coverage` (12 ROIs,
  v8→v9 hairline/crown/parting/lower-part), macro/crown/hairline aggregates, DOF proof,
  bloom/halation, determinism, post params, face path + skin verification, reference
  records. `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip
cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Crown macro: `macro-crown` (head-included top view of crown/whorl) for `sleek-long`
and `bubble-ponytail`. Hairline macro: `macro-hairline` (head-included front
hairline/temple close-up) for `chignon` and `high-ponytail`. Macro/crown/hairline
cameras 0.27–0.72 m (hairline 0.35 m) at 24 deg; macro-part/crown/hairline
head-included, macro-braid/end hair-only.

Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v9** over the 20 flat pairs: mean hair-mask luma shift **+0.51%**,
  edge ratio **1.066**, HF ratio **1.063** (grain + bloom + tone;
  no sharpening or added structure).
- **v8 → v9** (round-41 v8 JPEG evidence on task-216 sources vs round-42 v9 on task-219
  sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.84%**, hair edge ratio **0.966**, HF ratio
  **0.979**, hair mean abs diff 7.41/255 (range
  5.89–12.66); background mean abs diff
  0.49/255, background edge ratio 1.912, HF ratio
  1.605. Deltas include the task-219 60-strip/
  thinner-ribbon change; they are not evidence that v9 post is better. Background
  caveat: the v8 defocused backdrop edge energy is tiny, so the background edge ratio
  is noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair and background mean abs diff is only ~0.5/255 — no backdrop change,
  descriptive only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1491984
  pixels/frame blurred on average; 567049 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 201399; macro-part
  non-hair subject blur range [0, 189] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v9 frames (Rec.709, 0..1):

- mean luma 0.183–0.441 (aggregate 0.278)
- edge energy 0.0293–0.0743 (aggregate 0.0455)
- high-frequency energy 0.0212–0.0510 (aggregate 0.0318)
- 8x8 local contrast 0.0355–0.0737 (aggregate 0.0502)
- macro+crown+hairline frames (19): hair pixels mean 838388; mean luma 0.265; edge 0.0481; HF 0.0330
- crown macro (2): hair pixels mean 418338; mean luma 0.284; edge 0.0645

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
1x depth pass active): flat identical = **True**, v9 studio identical =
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
- Round-42 lookdev was built on the FROZEN task-219 sources (see provenance for hashes:
  hair_ribbons.rs 52a17eb6…, hair_ribbons.wgsl c5c71dec…,
  hair_scalp.rs 9d326920…, female_material.wgsl e7e3feba…,
  hair_ribbons/density.rs 449a45f9…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md ff580635… — includes the round-36/37/38/39/40/41/42 addenda).
  The full 46-preset gallery rebuild is task-219's own evidence; this directory is the
  selected studio look-dev refresh. task-219 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **38.51 MiB** (40,380,428 bytes; budget
  37–40 MiB, task-220 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-41 `v8/` evidence is q91 base/q83 macro, so the
  v8→v9 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-42 60-strip/thinner
  ribbons improve strand-edge density but cannot make the geometry, optics or head
  photographic.
- **Strand detail: modest/subtle improvement, still partial.** 60 strips/guide + thinner
  ribbons keep coverage/luma in the same range (+0.6%/+0.6%) and leave our hair-mask
  edge/HF flat-to-slightly-lower (0.998/0.996); the generator's Laplacian reports a
  modest +0.4–1.4% on some macro views and our macro frames show more fine strip
  edges. But strips remain flat ribbons, the braid still reads as a bundled rope,
  painted highlights/gaps persist, and tip/braid/flyaway status is materially
  unchanged. No strand count is claimed (coverage is a pixel-mask proxy).
- **Hairline/parting/crown carried from round 41**: lower-front bands + parting pink
  materially reduced vs v8; hairline-macro ROI bright-pink essentially unchanged; baby
  hairs are short fine dashes/wisps (subtle), not a feathered fringe; lower front
  hairline still pinkish; crown patch reduced-not-fixed; hairline silhouette still
  fairly circular; forehead/temple remain smooth mannequin skin.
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
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–41.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, strand striping, pale tips, fringe roots, the still-visible
  pink band of scalp with dashes over it, remaining crown patches (`macro-crown`),
  front-hairline/temple pink (`macro-hairline`), and mannequin skin. The
  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch
  artifact, not hair — is fixed by task-210 (v8→v9 non-regression above); a faint tonal
  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the
  tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
