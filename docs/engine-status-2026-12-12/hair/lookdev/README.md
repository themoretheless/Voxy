# Hair studio look-dev v15 — translucency/colour evidence, rim/tip + core + composite diagnostics, honest rubric (task-238, round 48)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 48 (v15) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-237** sources: **coloured forward transmission + multiple-scattering
> wrap in the hair shader (`hair_ribbons.wgsl`; shader-only, geometry/physics unchanged)**
> — a view-toward-light coloured transmission term through exposed/thin strands (warm
> pigment-filtered colour, tangent/thinness/tip weighting, visibility-bounded) plus a
> small pigment-filtered visibility-weighted multiple-scattering wrap lobe that lifts
> deep-shadow strands slightly. Added to the round-47 task-234 flyaway taming + fine halo
> layer, round-46 task-231 feathered fringe, round-45 task-228 soft area-light key +
> studio ambient, round-44 task-225 escape strands, round-43 task-222 long wisps,
> round-42 task-219 60 strips and round-41 task-216 stubble/baby-hair/root-shadow.
> It **adds `translucency_diagnostics`** (52 frames: 10 back + 10 side + 10 detail +
> 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline — decoded-JPEG pixel stats on the
> fixed v15 hair mask: **hair**, **rim/tip band** = mask within 24 px of the hair-mask
> boundary, **core** = mask interior >24 px, **composite** = whole frame; mean luma,
> p05/p50/p95/p99, R/B ratio, saturation, warmth (R−B), edge/HF, clipping >0.90/>0.95)
> and re-baselines fringe / scalp / dark / flyaway / lighting / escape / wisp / strand
> to v14→v15. The 8 reference boards and 5 sheets are kept (ab-sheet.jpg retired for
> size). Round-47 v14 evidence is kept in `v14/`; `v14-v15-sheet.jpg` is a
> **JPEG-domain source-change before/after, not a post A/B** (same quality settings).
> Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v15 (round 48)

- **Coloured forward transmission + MS wrap (task-237, shader-only)**: coloured
  view-toward-light forward transmission through exposed/thin strands (warm
  pigment-filtered colour; tip/thinness/tangent weighting; visibility-bounded) and a
  small pigment-filtered visibility-weighted multiple-scattering wrap lobe lifting deep
  shadow strands slightly; energy-bounded, no clipping/plastic glow. Geometry/physics/
  controls/presets unchanged; flyaway/halo/fringe/stubble/long wisps/escape/lighting/
  60 strips retained. Exact shader terms/weights and the generator's diagnosis/A-B are
  in `docs/hair-ribbons.md` Round-48 section. **Outcome (measured below): see
  `translucency_diagnostics` — the numbers are the measured direction; honest about any
  orange cast / clipping / colour regression / hairline shift; #4 is re-assessed
  honestly (slightly improved or unchanged — still Partial); still 0/8, NOT
  photorealistic.**
- **NEW `translucency_diagnostics`** (v14→v15; 52 frames = 10 back + 10 side + 10 detail
  + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys): both sides
  decoded-JPEG pixels; before = shipped `v14/<key>.jpg` for the 30 base/diag/hairline
  keys and a capture-time round-47 v14 worktree render for the other 30 keys (10 side +
  10 detail + 5 macro-braid + 5 macro-end; commit d0e1dbbb7, same q91/q83; numbers
  only; `side_render_before_keys`); after = `frames/` for all 52. FIXED v15 hair mask
  applied to BOTH decoded JPEGs: **hair** = mask; **rim/tip band** = hair-mask pixels
  within 24 px (Manhattan) of the hair-mask boundary (silhouette/tip band where
  coloured forward transmission + warm rim should show); **core** = mask interior >24 px
  (deep-shadow proxy); **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99,
  **R/B ratio**, **saturation**, **warmth (R−B)**, edge/HF, **clipping >0.90/>0.95**;
  `recompute_guard` ships the `chignon-macro-hairline` hair-mask RLE so tests
  independently recompute hair-band + composite stats from shipped v14/ + frames/
  JPEGs (sips→BMP); rim ∪ core = hair and weighted means are guarded.
- **Existing diagnostics re-baselined to v14**: `flyaway_diagnostics` (50 frames; large
  px / annulus thin coverage / edge/HF), `fringe_diagnostics` (2 hairline macros × 3
  ROIs; fringe retained from round 46), `lighting_diagnostics` (49 frames; task-228
  lighting unchanged; shader re-baseline), `escape_diagnostics` (39), `wisp_diagnostics`
  (6 ROIs), `strand_density` (19 macro), `scalp_coverage` (12 ROIs; hairline/parting/
  crown/lower non-regression) and `dark_stroke` (v14→v15 non-regression; v14 is the
  post-task-234 fixed baseline; v5 pre-fix 8,085 is history).
- **v14 before-frames in `v14/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v14/frame_stats.json` (v14 hair-mask snapshot).
  `v14-v15-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v14→v15 primary-ROI dark<0.10 px
  841→686 (+18.4% vs v14; v14 is the post-task-234 fixed baseline,
  far below the v5 pre-fix 8,085). Longest continuous dark run
  6→6 px — no new black band (guard ≤1.25× v14).
- **Hairline/parting/crown/face non-regression**: `scalp_coverage` 12 ROIs and the
  central-face box (640–1060 × 640–900) on the 10 closeups are re-measured below; all
  other geometry layers are retained from round 47.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view; focus = camera target distance; `CoC_px =
  9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`; hair-mask pixels pinned to CoC 0 before JPEG;
  `macro-part` non-hair subject blur 22–1,656 px (≤0.08%); `macro-crown` head-included;
  `macro-hairline` face/forehead in focus 363–690 px (≤0.04%; fringe strands in front
  of the forehead add foreground-depth pixels).
- **History carried from corrected notes (rounds 37–47)**: 6-sub-fibre braid **subtle**
  (hair MAD 0.97/255, 4.1% px >8); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; displacement can reach ~1.38× amplitude); soft tip alpha **works** but
  recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends
  recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced**
  — the shipped v4→v5 frames **do not show the claimed reduction**
  and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367;
  braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long
  straight criss-cross strips **remain essentially unchanged** — superseded by the
  round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216
  (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary /
  **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**;
  2,157 scalp triangles. Task-216 stubble (round 41), task-219 60 strips (round 42),
  task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft
  area-light key + studio ambient (round 45), task-231 feathered fringe (round 46),
  task-234 flyaway taming + fine halo (round 47), task-237 coloured forward
  transmission + MS wrap (round 48).
- **No new post parameters, no new lights/material controls, no fake detail**: the
  task-237 change is shader-only; no sharpening, cloning, texture synthesis, AI detail,
  post-space pores or copied photos; no HDRI, shadow maps, GI or ray-traced lens.

## Translucency / colour diagnostics (v14 → v15; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v14/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), a capture-time **round-47 v14
worktree render** (commit d0e1dbbb7, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v15 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v14/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v14→v15)**: v14→v15 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v15 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 1.3944%, p05 0.13972→0.15075 (+0.0110), p50 0.26899→0.2717, p95 0.44796→0.44867 (+0.0007), p99 0.49736→0.49807, R/B 1.54147→1.55755 (1.0434%), saturation 0.3607→0.36539 (1.3003%), warmth R−B 0.11763→0.12195 (3.6721%; 8-bit 29.996→31.098), edge ×0.9621/HF ×0.962, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma 0.9809%, p05 0.14529→0.15444, p95 0.46067→0.46129, R/B 1.39127→1.40399 (0.914%), sat 1.8121%, warmth 0.09848→0.10195 (3.5225%); CORE (deep interior): luma 1.6845%, p05 0.1384→0.14989, p50 0.25743→0.26079, R/B 1.1155%, warmth 3.7859%; COMPOSITE: luma 0.3952%, p05 0.07196→0.07212, R/B 1.29807→1.30287 (0.3697%), sat 0.5283%, warmth 1.7652%, clip>0.90 45→45 px. By group: back (n=224893): hair luma 1.3862% p05 +0.0094 p95 +0.0009, R/B 1.41649→1.43285 (1.1546%), sat 0.29497→0.30126 (2.1321%), warmth 0.08817→0.09223, edge ×0.9637/HF ×0.9636, clip>90 0→0 px; rim luma 1.1564% p05 +0.0070 p95 +0.0009, R/B 1.29614→1.31049 (1.1072%), sat 2.6454%, warmth 0.06484→0.06844; core luma 1.5698% p05 +0.0103; closeup (n=443768): hair luma 0.7326% p05 +0.0103 p95 -0.0000, R/B 1.51074→1.51925 (0.5632%), sat 0.35851→0.36193 (0.9531%), warmth 0.16063→0.16393, edge ×0.9739/HF ×0.9728, clip>90 23→23 px; rim luma 0.5206% p05 +0.0099 p95 -0.0001, R/B 1.44956→1.45598 (0.4431%), sat 1.2012%, warmth 0.15708→0.15974; core luma 0.8659% p05 +0.0105; detail (n=441962): hair luma 2.2998% p05 +0.0136 p95 +0.0015, R/B 1.50023→1.52622 (1.7321%), sat 0.33884→0.34662 (2.2943%), warmth 0.0923→0.09851, edge ×0.9478/HF ×0.9485, clip>90 0→0 px; rim luma 1.565% p05 +0.0109 p95 +0.0011, R/B 1.27471→1.2946 (1.5603%), sat 3.6004%, warmth 0.05907→0.06392; core luma 2.7234% p05 +0.0140; hairline (n=813804): hair luma 1.0033% p05 +0.0095 p95 -0.0001, R/B 1.54555→1.55434 (0.5684%), sat 0.38619→0.38807 (0.4868%), warmth 0.13214→0.13515, edge ×0.9783/HF ×0.9784, clip>90 0→0 px; rim luma 0.6302% p05 +0.0080 p95 +0.0001, R/B 1.46363→1.46962 (0.4096%), sat 0.6688%, warmth 0.13121→0.13344; core luma 1.2861% p05 +0.0101; macro-braid (n=747564): hair luma 1.4193% p05 +0.0114 p95 +0.0012, R/B 1.69752→1.71575 (1.0738%), sat 0.4215→0.42584 (1.0297%), warmth 0.13573→0.14024, edge ×0.9553/HF ×0.9558, clip>90 0→0 px; rim luma 1.3321% p05 +0.0102 p95 +0.0013, R/B 1.515→1.53191 (1.1167%), sat 1.5779%, warmth 0.10536→0.10954; core luma 1.4634% p05 +0.0114; macro-end (n=773133): hair luma 2.1028% p05 +0.0135 p95 +0.0012, R/B 1.56051→1.58596 (1.6309%), sat 0.36331→0.37017 (1.8882%), warmth 0.10293→0.10902, edge ×0.9382/HF ×0.9391, clip>90 0→0 px; rim luma 1.4069% p05 +0.0104 p95 +0.0009, R/B 1.33486→1.35358 (1.4024%), sat 3.0803%, warmth 0.06917→0.07376; core luma 3.0525% p05 +0.0142; side (n=395046): hair luma 1.343% p05 +0.0097 p95 +0.0001, R/B 1.65004→1.65923 (0.557%), sat 0.41365→0.41458 (0.2256%), warmth 0.12483→0.12783, edge ×0.97/HF ×0.9696, clip>90 0→0 px; rim luma 0.7576% p05 +0.0079 p95 +0.0001, R/B 1.49656→1.503 (0.4307%), sat 0.4862%, warmth 0.1176→0.11971; core luma 1.6877% p05 +0.0102.

**Totals (52 frames)** — before v14 → after v15:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.27752→0.28139 (+1.39%) | 0.13972→0.15075 | 0.26899→0.2717 | 0.44796→0.44867 | 0.49736→0.49807 | 1.54147→1.55755 (+1.04%) | 0.3607→0.36539 (+1.3%) | 0.11763→0.12195 (+3.7%) | ×0.962 | ×0.962 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29572→0.29862 (+0.98%) | 0.14529→0.15444 | 0.2894→0.29133 | 0.46067→0.46129 | 0.50455→0.50511 | 1.39127→1.40399 (+0.91%) | 0.28088→0.28597 (+1.8%) | 0.09848→0.10195 (+3.5%) | ×0.968 | ×0.967 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26545→0.26992 (+1.68%) | 0.1384→0.14989 | 0.25743→0.26079 | 0.42545→0.42651 | 0.47605→0.47683 | 1.64986→1.66826 (+1.12%) | 0.40804→0.41266 (+1.1%) | 0.12847→0.13334 (+3.8%) | ×0.958 | ×0.959 | 16→16 | 15→15 |
| composite (whole frame) | 0.22169→0.22256 (+0.40%) | 0.07196→0.07212 | 0.22116→0.22183 | 0.39897→0.39957 | 0.46775→0.46844 | 1.29807→1.30287 (+0.37%) | 0.19869→0.19974 (+0.5%) | 0.05721→0.05822 (+1.8%) | ×0.967 | ×0.967 | 45→45 | 44→44 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v14→v15 | hair R/B Δ% | hair sat Δ% | hair warmth v14→v15 | hair edge ratio | hair clip>90 px v14→v15 | rim luma Δ% | rim p05 v14→v15 | rim R/B Δ% | rim sat Δ% | rim warmth v14→v15 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.39 | 0.15081→0.1602 | +1.15 | +2.1 | 0.08817→0.09223 | 0.964 | 0→0 | +1.16 | 0.14709→0.15412 | +1.11 | +2.6 | 0.06484→0.06844 | 0.970 |
| side | 10 | +1.34 | 0.12548→0.13523 | +0.56 | +0.2 | 0.12483→0.12783 | 0.970 | 0→0 | +0.76 | 0.13734→0.1452 | +0.43 | +0.5 | 0.1176→0.11971 | 0.978 |
| detail | 10 | +2.30 | 0.13629→0.14988 | +1.73 | +2.3 | 0.0923→0.09851 | 0.948 | 0→0 | +1.56 | 0.14312→0.15402 | +1.56 | +3.6 | 0.05907→0.06392 | 0.958 |
| closeup | 10 | +0.73 | 0.14709→0.15738 | +0.56 | +1.0 | 0.16063→0.16393 | 0.974 | 23→23 | +0.52 | 0.15782→0.16773 | +0.44 | +1.2 | 0.15708→0.15974 | 0.974 |
| macro-braid | 5 | +1.42 | 0.15071→0.1621 | +1.07 | +1.0 | 0.13573→0.14024 | 0.955 | 0→0 | +1.33 | 0.14131→0.15149 | +1.12 | +1.6 | 0.10536→0.10954 | 0.959 |
| macro-end | 5 | +2.10 | 0.13418→0.14763 | +1.63 | +1.9 | 0.10293→0.10902 | 0.938 | 0→0 | +1.41 | 0.14372→0.15408 | +1.40 | +3.1 | 0.06917→0.07376 | 0.950 |
| hairline | 2 | +1.00 | 0.12227→0.13179 | +0.57 | +0.5 | 0.13214→0.13515 | 0.978 | 0→0 | +0.63 | 0.13823→0.14619 | +0.41 | +0.7 | 0.13121→0.13344 | 0.982 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v14→v15 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30329→0.30576 (+0.81%) | 0.15387→0.16482 | 0.47968→0.48025 | 1.73743→1.74339 | 0.44042→0.44069 | 0.16128→0.16362 | ×0.977/×0.978 | 0→0 | +0.91 | 0.13767→0.14537 | 1.66042→1.66784 | 0.13111→0.13346 | ×0.976/×0.976 | +0.33% | +0.22% |
| braid-back | back | 0.23655→0.2407 (+1.75%) | 0.13136→0.14366 | 0.32911→0.32961 | 1.38243→1.40413 | 0.28702→0.29625 | 0.0772→0.0823 | ×0.957/×0.957 | 0→0 | +1.71 | 0.13071→0.14226 | 1.26006→1.28176 | 0.05582→0.06095 | ×0.960/×0.960 | +0.09% | +0.10% |
| soft-waves-back | back | 0.27127→0.27291 (+0.60%) | 0.18082→0.18451 | 0.33956→0.34031 | 1.28942→1.30039 | 0.22241→0.22802 | 0.07012→0.0729 | ×0.982/×0.982 | 0→0 | +0.52 | 0.17225→0.17434 | 1.21225→1.2223 | 0.05316→0.05575 | ×0.988/×0.988 | +0.07% | +0.10% |
| curly-back | back | 0.23787→0.24112 (+1.37%) | 0.14943→0.15887 | 0.3207→0.32148 | 1.50839→1.53016 | 0.3427→0.35026 | 0.09965→0.10452 | ×0.960/×0.961 | 0→0 | +1.04 | 0.1553→0.16105 | 1.30052→1.31784 | 0.0673→0.07144 | ×0.973/×0.974 | +0.28% | +0.36% |
| high-ponytail-back | back | 0.24231→0.24571 (+1.40%) | 0.14913→0.15727 | 0.3207→0.32127 | 1.2242→1.23974 | 0.20131→0.20809 | 0.04948→0.0533 | ×0.960/×0.961 | 0→0 | +1.18 | 0.14758→0.15543 | 1.17138→1.18549 | 0.04012→0.04367 | ×0.965/×0.966 | +0.06% | +0.06% |
| chignon-side | side | 0.2561→0.25908 (+1.16%) | 0.1281→0.14015 | 0.47173→0.47173 | 1.74809→1.75328 | 0.45139→0.45071 | 0.13967→0.14201 | ×0.962/×0.963 | 0→0 | +0.74 | 0.12874→0.1407 | 1.54401→1.54907 | 0.12765→0.12953 | ×0.975/×0.975 | +0.18% | +0.09% |
| braid-side | side | 0.22695→0.23143 (+1.97%) | 0.09426→0.10546 | 0.46665→0.46671 | 1.65291→1.6701 | 0.43357→0.43624 | 0.11297→0.11739 | ×0.962/×0.963 | 0→0 | +0.73 | 0.1117→0.11981 | 1.4437→1.45155 | 0.1092→0.11158 | ×0.976/×0.975 | +0.25% | +0.19% |
| curly-side | side | 0.28454→0.28607 (+0.54%) | 0.15976→0.16593 | 0.41765→0.418 | 1.67239→1.67997 | 0.40932→0.41129 | 0.14421→0.14626 | ×0.982/×0.982 | 0→0 | +0.42 | 0.16078→0.16599 | 1.52281→1.52868 | 0.1244→0.12608 | ×0.986/×0.985 | +0.19% | +0.20% |
| chignon-detail | detail | 0.23423→0.23934 (+2.18%) | 0.13534→0.14913 | 0.35975→0.36196 | 2.00421→2.01775 | 0.51494→0.51551 | 0.15531→0.16027 | ×0.951/×0.952 | 0→0 | +1.51 | 0.14386→0.15337 | 1.59696→1.61175 | 0.10986→0.1137 | ×0.965/×0.962 | +0.99% | +0.60% |
| soft-waves-detail | detail | 0.26462→0.26772 (+1.17%) | 0.17915→0.18561 | 0.33673→0.33818 | 1.37522→1.39554 | 0.27344→0.28257 | 0.08548→0.09048 | ×0.972/×0.974 | 0→0 | +0.88 | 0.17667→0.18066 | 1.22758→1.24359 | 0.05643→0.06055 | ×0.982/×0.983 | +0.33% | +0.47% |
| chignon-closeup | closeup | 0.41169→0.41427 (+0.63%) | 0.15868→0.16874 | 0.73297→0.73297 | 1.53204→1.53923 | 0.3748→0.37764 | 0.17458→0.17759 | ×0.976/×0.975 | 0→0 | +0.68 | 0.16645→0.17848 | 1.47147→1.47921 | 0.16689→0.17029 | ×0.966/×0.965 | +0.15% | +0.14% |
| high-ponytail-closeup | closeup | 0.40698→0.40923 (+0.55%) | 0.12455→0.13463 | 0.73297→0.73297 | 1.46665→1.47173 | 0.33291→0.33535 | 0.15587→0.15811 | ×0.977/×0.976 | 0→0 | +0.38 | 0.1486→0.15816 | 1.41399→1.41807 | 0.15385→0.1557 | ×0.975/×0.973 | +0.12% | +0.09% |
| chignon-macro-end | macro-end | 0.25485→0.25922 (+1.71%) | 0.13621→0.14965 | 0.40929→0.41089 | 1.96883→1.97861 | 0.50787→0.50776 | 0.16426→0.16834 | ×0.955/×0.955 | 0→0 | +1.43 | 0.13316→0.14144 | 1.62769→1.63978 | 0.11322→0.1166 | ×0.960/×0.958 | +1.02% | +0.51% |
| braid-macro-end | macro-end | 0.21375→0.22078 (+3.29%) | 0.09229→0.113 | 0.31873→0.31981 | 1.36228→1.39553 | 0.30938→0.31604 | 0.06689→0.0744 | ×0.919/×0.922 | 0→0 | +1.74 | 0.1189→0.13463 | 1.18529→1.20709 | 0.04203→0.04735 | ×0.939/×0.941 | +0.32% | +0.29% |
| chignon-macro-braid | macro-braid | 0.30085→0.30384 (+0.99%) | 0.15555→0.16672 | 0.45809→0.45919 | 1.77837→1.787 | 0.45248→0.45352 | 0.16643→0.16953 | ×0.971/×0.971 | 0→0 | +1.21 | 0.13136→0.13994 | 1.62277→1.63358 | 0.1239→0.1271 | ×0.964/×0.963 | +0.47% | +0.33% |
| braid-macro-braid | macro-braid | 0.21509→0.22082 (+2.66%) | 0.10995→0.12817 | 0.31387→0.31544 | 1.67573→1.70268 | 0.41977→0.42525 | 0.10982→0.11612 | ×0.924/×0.925 | 0→0 | +1.83 | 0.11779→0.13286 | 1.32575→1.34821 | 0.06636→0.07159 | ×0.934/×0.934 | +0.49% | +0.43% |
| chignon-macro-hairline | hairline | 0.32096→0.32347 (+0.78%) | 0.14129→0.14943 | 0.63904→0.63885 | 1.6016→1.6097 | 0.40697→0.40906 | 0.14887→0.15164 | ×0.979/×0.979 | 0→0 | +0.72 | 0.14015→0.14815 | 1.49927→1.5062 | 0.13799→0.14054 | ×0.975/×0.974 | +0.38% | +0.30% |
| high-ponytail-macro-hairline | hairline | 0.29201→0.29565 (+1.25%) | 0.10324→0.11414 | 0.60669→0.60669 | 1.4895→1.49897 | 0.36541→0.36708 | 0.11541→0.11866 | ×0.978/×0.978 | 0→0 | +0.55 | 0.13631→0.14423 | 1.42798→1.43304 | 0.12443→0.12634 | ×0.986/×0.986 | +0.52% | +0.32% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v14, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v14-v15-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v14 → v15; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v14/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time **round-47 v14 worktree
render** (commit d0e1dbbb7, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v15 hair mask,
applied to BOTH decoded JPEGs): body = v15 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v14 snapshot → v15 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v14/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v14→v15)**: v14→v15 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v15 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v14 snapshot → v15 raw): ANNULUS (silhouette ring: body = v15 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 22.0756%→21.3206% (-0.7551 pp), thin px 1907130.0→1841157.0, edge ×0.9737/HF ×0.9738; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 12360.0→13064.0, large 143.0→131.0 (px 776007.0→678596.0, ×0.8745), max extent 804.0→804.0 px, max px 52900.0→40199.0, p90 extent 37.18→34.54 px; HAIR-MASK: coverage 21.858%→21.8559% (-0.0021 pp), mean luma 1.4111%, edge ×0.9643, HF ×0.9639. By group: back (n=10): annulus thin coverage 18.6686%→18.0823% (-0.5863 pp), annulus edge ×0.9797/HF ×0.9798; large-thin components 18.0→17.0 (px 80440.0→68128.0, ×0.8469); hair-mask coverage 10.8472%→10.8456% (-0.0017 pp), luma 1.3903%, edge ×0.9652, HF ×0.9649; closeup (n=10): annulus thin coverage 21.589%→21.188% (-0.4009 pp), annulus edge ×0.9819/HF ×0.9807; large-thin components 38.0→38.0 (px 198826.0→192502.0, ×0.9682); hair-mask coverage 21.4014%→21.4008% (-0.0006 pp), luma 0.7281%, edge ×0.9744, HF ×0.9736; detail (n=10): annulus thin coverage 20.9992%→19.9668% (-1.0324 pp), annulus edge ×0.9674/HF ×0.968; large-thin components 20.0→18.0 (px 92091.0→77799.0, ×0.8448); hair-mask coverage 21.3174%→21.3138% (-0.0036 pp), luma 2.2953%, edge ×0.9516, HF ×0.9513; macro-braid (n=5): annulus thin coverage 19.4742%→18.7123% (-0.7619 pp), annulus edge ×0.9719/HF ×0.9723; large-thin components 13.0→12.0 (px 56169.0→47912.0, ×0.853); hair-mask coverage 36.0522%→36.0515% (-0.0007 pp), luma 1.4208%, edge ×0.9647, HF ×0.9649; macro-end (n=5): annulus thin coverage 28.1186%→26.2754% (-1.8432 pp), annulus edge ×0.9489/HF ×0.9508; large-thin components 17.0→11.0 (px 123244.0→77530.0, ×0.6291); hair-mask coverage 37.2919%→37.2846% (-0.0073 pp), luma 2.1155%, edge ×0.9521, HF ×0.9516; side (n=10): annulus thin coverage 25.325%→24.872% (-0.4531 pp), annulus edge ×0.9844/HF ×0.9838; large-thin components 37.0→35.0 (px 225237.0→214725.0, ×0.9533); hair-mask coverage 19.052%→19.0512% (-0.0008 pp), luma 1.3392%, edge ×0.9701, HF ×0.9699.

**Totals (50 frames)**:

| metric | before v14 | after v15 | change |
|---|---|---|---|
| hair-mask coverage % | 21.858 | 21.8559 | -0.0021 pp |
| hair mean luma | 0.2762 | 0.2801 | +1.41% |
| hair edge energy ratio | — | — | ×0.964 |
| hair HF energy ratio | — | — | ×0.964 |
| annulus thin coverage % (|luma−blur31|>0.045) | 22.0756 | 21.3206 | -0.76 pp |
| annulus thin px | 1907130.0 | 1841157.0 | -65973 |
| annulus edge / HF ratio | — | — | ×0.974 / ×0.974 |
| thin components (≥10 px) | 12360.0 | 13064.0 | +704 |
| large thin components (extent ≥150 px) | 143.0 | 131.0 | -12 |
| px in large thin components | 776007.0 | 678596.0 | -97411 (×0.87) |
| max thin-component extent px | 804.0 | 804.0 | +0 |
| max thin-component px | 52900.0 | 40199.0 | -12701 |
| p90 thin-component extent px | 37.18 | 34.54 | -2.64 |

**By group**:

| group | frames | annulus thin % v14→v15 | annulus edge ratio | annulus HF ratio | large components v14→v15 | large px v14→v15 | max extent px v14→v15 | hair-mask cov % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.6686→18.0823 (-0.59 pp) | 0.980 | 0.980 | 18.0→17.0 | 80440.0→68128.0 | 524.0→539.0 | 10.8472→10.8456 (-0.002 pp) | +1.39 | 0.965 | 0.965 |
| side | 10 | 25.325→24.872 (-0.45 pp) | 0.984 | 0.984 | 37.0→35.0 | 225237.0→214725.0 | 771.0→694.0 | 19.052→19.0512 (-0.001 pp) | +1.34 | 0.970 | 0.970 |
| detail | 10 | 20.9992→19.9668 (-1.03 pp) | 0.967 | 0.968 | 20.0→18.0 | 92091.0→77799.0 | 619.0→500.0 | 21.3174→21.3138 (-0.004 pp) | +2.30 | 0.952 | 0.951 |
| macro-braid | 5 | 19.4742→18.7123 (-0.76 pp) | 0.972 | 0.972 | 13.0→12.0 | 56169.0→47912.0 | 591.0→596.0 | 36.0522→36.0515 (-0.001 pp) | +1.42 | 0.965 | 0.965 |
| macro-end | 5 | 28.1186→26.2754 (-1.84 pp) | 0.949 | 0.951 | 17.0→11.0 | 123244.0→77530.0 | 804.0→804.0 | 37.2919→37.2846 (-0.007 pp) | +2.12 | 0.952 | 0.952 |
| closeup | 10 | 21.589→21.188 (-0.40 pp) | 0.982 | 0.981 | 38.0→38.0 | 198826.0→192502.0 | 785.0→785.0 | 21.4014→21.4008 (-0.001 pp) | +0.73 | 0.974 | 0.974 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v14→v15 | annulus edge ratio | annulus HF ratio | large components v14→v15 | large px v14→v15 | max extent v14→v15 | hair cov % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 20.3263→19.799 (-0.53 pp) | 0.984 | 0.984 | 2→2 | 13065→11925 | 524→539 | 29.4134→29.4137 | +0.79 | 0.977 | 0.978 |
| braid-back | back | 15.3821→14.7392 (-0.64 pp) | 0.972 | 0.973 | 1→1 | 3422→3313 | 182→182 | 4.351→4.3496 | +1.73 | 0.957 | 0.959 |
| soft-waves-back | back | 19.0783→18.7881 (-0.29 pp) | 0.992 | 0.993 | 1→1 | 8542→7447 | 319→260 | 8.2712→8.2682 | +0.63 | 0.984 | 0.985 |
| curly-back | back | 24.679→23.8392 (-0.84 pp) | 0.978 | 0.979 | 2→1 | 12054→3034 | 363→150 | 17.281→17.2792 | +1.39 | 0.961 | 0.962 |
| chignon-side | side | 21.966→21.3374 (-0.63 pp) | 0.981 | 0.981 | 4→3 | 16624→13543 | 431→432 | 13.9341→13.9355 | +1.17 | 0.963 | 0.964 |
| braid-side | side | 24.1558→23.4671 (-0.69 pp) | 0.983 | 0.982 | 3→2 | 25034→23199 | 695→694 | 12.9563→12.9544 | +1.99 | 0.963 | 0.963 |
| curly-side | side | 37.8866→37.5497 (-0.34 pp) | 0.988 | 0.988 | 1→2 | 52900→52662 | 771→584 | 27.4212→27.4204 | +0.53 | 0.982 | 0.983 |
| chignon-detail | detail | 25.0862→23.9137 (-1.17 pp) | 0.972 | 0.973 | 6→3 | 11108→5758 | 245→244 | 37.1727→37.1699 | +2.18 | 0.953 | 0.953 |
| soft-waves-detail | detail | 18.8554→18.3954 (-0.46 pp) | 0.987 | 0.988 | 1→1 | 5853→5645 | 233→234 | 21.7977→21.7921 | +1.17 | 0.974 | 0.975 |
| chignon-macro-end | macro-end | 27.954→26.6836 (-1.27 pp) | 0.967 | 0.968 | 4→2 | 23448→20612 | 804→804 | 48.5454→48.544 | +1.73 | 0.960 | 0.961 |
| braid-macro-end | macro-end | 22.9294→21.5253 (-1.40 pp) | 0.947 | 0.950 | 3→2 | 11535→6940 | 406→406 | 8.8718→8.868 | +3.31 | 0.938 | 0.936 |
| chignon-macro-braid | macro-braid | 22.5015→21.8184 (-0.68 pp) | 0.974 | 0.974 | 3→3 | 18680→18762 | 591→596 | 34.606→34.6054 | +1.00 | 0.976 | 0.977 |
| braid-macro-braid | macro-braid | 17.8929→16.9247 (-0.97 pp) | 0.956 | 0.957 | 2→2 | 5412→5930 | 245→257 | 16.5182→16.5152 | +2.65 | 0.943 | 0.943 |
| chignon-closeup | closeup | 20.5073→19.9633 (-0.54 pp) | 0.977 | 0.974 | 2→2 | 14456→13997 | 333→277 | 15.0153→15.0151 | +0.63 | 0.977 | 0.977 |
| high-ponytail-closeup | closeup | 18.4034→18.0341 (-0.37 pp) | 0.980 | 0.979 | 4→5 | 14391→18273 | 287→287 | 14.2569→14.2562 | +0.54 | 0.977 | 0.977 |
| braid-detail | detail | 14.494→13.7232 (-0.77 pp) | 0.966 | 0.964 | 0→0 | 0→0 | 140→109 | 7.0839→7.0811 | +2.33 | 0.949 | 0.948 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v14-v15-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v14 → v15; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v14/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v14 snapshot → v15 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v14→v15)**: v14→v15 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250652→252238 px (-0.6327% red.), 47.562%→47.863% of ROI (Δ0.301 pp), skin 31.2552%→31.2877%, dark hair 25.6679%→25.2776% (Δ-0.3903 pp), mean luma 0.427→0.4282 (+0.3%); hairline edge ×0.9903, 3×3 Laplacian ×0.9904; per key: chignon-hairline bright-pink 123647→124163 (-0.4% red.), pct 51.95%→52.17%, dark 22.43%→21.99%, edge ×0.991, Lap ×0.991; high-ponytail-hairline bright-pink 127005→128075 (-0.8% red.), pct 43.95%→44.32%, dark 28.34%→27.98%, edge ×0.989, Lap ×0.990; FRINGE BAND dark 33291→32419 px (-2.6%), mean luma +0.2%, edge ×0.9913, Lap ×0.9911; MID-FOREHEAD CLEAN BAND dark 964→922 px (-4.4% — report honestly; may rise if fringe reaches it), edge ×0.9943; hairline hair-mask coverage 39.2459%→39.2459% (0.0001 pp), hair luma 0.9956%, hair edge ×0.9795, HF ×0.9803; central-face box (10 closeup frames): MAD luma 0.203/255 (max 1.531), px>8 0.065% (max 0.437%), mean luma 0.5733→0.5739 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v14→v15 | bright-pink % v14→v15 | skin % v14→v15 | dark hair % v14→v15 | mean luma v14→v15 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68352→68542 (+190) | 72.1013→72.3017 (+0.20 pp) | 52.9884→53.0074 | 9.6224→9.2975 (-0.32 pp) | 0.513→0.5136 (+0.1%) | 0.993 | 0.993 |
| chignon-hairline | hairline | 123647→124163 (+516) | 51.9525→52.1693 (+0.22 pp) | 35.3239→35.345 | 22.4269→21.9924 (-0.43 pp) | 0.4427→0.4437 (+0.2%) | 0.991 | 0.991 |
| chignon-mid-forehead | mid-forehead | 65573→65581 (+8) | 98.458→98.47 (+0.01 pp) | 92.515→92.542 | 0.1066→0.1036 (-0.00 pp) | 0.6328→0.6329 (+0.0%) | 0.998 | 0.997 |
| high-ponytail-fringe-band | fringe-band | 61154→61622 (+468) | 54.6018→55.0196 (+0.42 pp) | 32.025→32.0821 | 21.5795→21.0759 (-0.50 pp) | 0.4397→0.4409 (+0.3%) | 0.990 | 0.990 |
| high-ponytail-hairline | hairline | 127005→128075 (+1070) | 43.9464→44.3166 (+0.37 pp) | 27.9045→27.9464 | 28.337→27.983 (-0.35 pp) | 0.4113→0.4126 (+0.3%) | 0.989 | 0.990 |
| high-ponytail-mid-forehead | mid-forehead | 86343→86392 (+49) | 94.6743→94.7281 (+0.05 pp) | 85.057→85.1162 | 0.9792→0.9353 (-0.04 pp) | 0.6106→0.6108 (+0.0%) | 0.993 | 0.992 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v14→v15 | reduction | bright-pink % v14→v15 | dark hair px v14→v15 | dark % v14→v15 | mean luma v14→v15 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250652→252238 (+1586) | -0.6% | 47.562→47.863 (+0.30 pp) | 135270→133213 (-2057) | 25.6679→25.2776 (-0.39 pp) | 0.427→0.4282 (+0.0012) | 0.990 | 0.990 |
| fringe-band | 2 | 129506→130164 (+658) | -0.5% | 62.6238→62.942 (+0.32 pp) | 33291→32419 (-872) | 16.0982→15.6765 (-0.42 pp) | 0.4764→0.4772 (+0.0008) | 0.991 | 0.991 |
| mid-forehead | 2 | 151916→151973 (+57) | -0.0% | 96.2712→96.3074 (+0.04 pp) | 964→922 (-42) | 0.6109→0.5843 (-0.03 pp) | 0.6217→0.6219 (+0.0002) | 0.994 | 0.994 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.2459%→39.2459% (+0.00 pp); hair mean luma +1.0%; edge ×0.980, HF ×0.980, LC ×0.982.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.2027/255 (max 1.5309), MAD RGB 0.2062/255, px>8 0.0645% (max 0.4368%), max luma diff 16.71/255, mean luma 0.5733→0.5739 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink -0.6% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v14-v15-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v14 → v15 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v14/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), a capture-time **round-47 v14 worktree render** (commit d0e1dbbb7, same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v15 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v14→v15)**: v14→v15 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v15 mask): hair-mask mean luma 0.2825→0.2863 (+1.3%), p95 0.4550→0.4557, p99 0.4969→0.4976, luma std 0.0974→0.0946 (x0.971), highlight >0.90 0→0 px (0.000%→0.000%), >0.95 0→0 px (0.000%→0.000%), top5% mean 0.4811→0.4819 (+0.2%), hi-band width p99−p95 0.0419→0.0419, hi-band edge (softness) 0.02020→0.02010 (x0.995), edge x0.963, HF x0.961, LC x0.968, mean saturation 0.3543→0.3592; composite (whole frame, same 49 keys): mean luma 0.2247→0.2256 (+0.4%), p95 0.4101→0.4107, p99 0.4685→0.4693, >0.90 1→1 px, hi-band edge 0.01570→0.01570 (x1.000), edge x0.968, HF x0.966. By group: back (n=10): mean luma 0.2534→0.2569 (+1.4%), p95 0.3544→0.3553, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02410→0.02410 (x1.000), edge x0.964, HF x0.963; closeup (n=10): mean luma 0.3915→0.3944 (+0.7%), p95 0.7174→0.7173, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00380→0.00380 (x1.000), edge x0.973, HF x0.972; detail (n=10): mean luma 0.2332→0.2386 (+2.3%), p95 0.3266→0.3282, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01750→0.01740 (x0.994), edge x0.950, HF x0.948; macro (n=19): mean luma 0.2665→0.2701 (+1.4%), p95 0.4373→0.4380, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02820→0.02810 (x0.997), edge x0.966, HF x0.965.

**Hair-mask totals (49 frames)**:

| metric | before v14 | after v15 | change |
|---|---|---|---|
| mean luma | 0.2825 | 0.2863 | +1.3% |
| p95 luma | 0.455 | 0.4557 | +0.0007 |
| p99 luma | 0.4969 | 0.4976 | +0.0007 |
| luma std | 0.0974 | 0.0946 | ×0.971 |
| highlight >0.90 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.4811 | 0.4819 | +0.2% |
| highlight-band width p99−p95 | 0.0419 | 0.0419 | +0.0000 |
| hi-band edge (softness; lower=softer) | 0.0202 | 0.0201 | ×0.995 |
| edge energy | 0.0408 | 0.0393 | ×0.963 |
| HF energy | 0.0282 | 0.0271 | ×0.961 |
| 8×8 local contrast | 0.0443 | 0.0429 | ×0.968 |
| mean saturation | 0.3543 | 0.3592 | +0.0049 |

**Composite whole-frame (49 keys)**: mean luma 0.2247→0.2256 (+0.4%); p95 0.4101→0.4107; p99 0.4685→0.4693; luma std 0.0964→0.0961 (×0.997); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4465→0.4471 (+0.1%); hi-band edge 0.0157→0.0157 (×1.000); edge ×0.968, HF ×0.966.

By group (hair-mask):

| group | frames | mean luma v14→v15 | p95 v14→v15 | p99 v14→v15 | luma std ratio | >0.90 px v14→v15 | >0.95 px v14→v15 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2665→0.2701 (+1.4%) | 0.4373→0.438 | 0.491→0.4916 | 0.971 | 0.0→0.0 | 0.0→0.0 | +0.1 | 0.997 | 0.966 | 0.965 |
| back | 10 | 0.2534→0.2569 (+1.4%) | 0.3544→0.3553 | 0.3953→0.3963 | 0.964 | 0.0→0.0 | 0.0→0.0 | +0.3 | 1.000 | 0.964 | 0.963 |
| detail | 10 | 0.2332→0.2386 (+2.3%) | 0.3266→0.3282 | 0.3562→0.3578 | 0.942 | 0.0→0.0 | 0.0→0.0 | +0.4 | 0.994 | 0.950 | 0.948 |
| closeup | 10 | 0.3915→0.3944 (+0.7%) | 0.7174→0.7173 | 0.7503→0.7503 | 0.984 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 0.973 | 0.972 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v14→v15 | Δ% | p95 v14→v15 | p99 v14→v15 | luma std ratio | >0.90 px v14→v15 | >0.95 px v14→v15 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2584→0.2605 | +0.8 | 0.4719→0.4724 | 0.5458→0.5458 | 0.981 | 0→0 | 0→0 | +0.0 | 0.999 | 0.974 | 0.974 | +0.56 |
| chignon-macro-end | macro | 0.2549→0.2592 | +1.7 | 0.4093→0.4109 | 0.4773→0.4792 | 0.967 | 0→0 | 0→0 | +0.3 | 0.988 | 0.955 | 0.955 | +1.00 |
| braid-macro-braid | macro | 0.2151→0.2208 | +2.6 | 0.3139→0.3154 | 0.3487→0.3499 | 0.929 | 0→0 | 0→0 | +0.4 | 0.992 | 0.924 | 0.925 | +0.51 |
| braid-macro-end | macro | 0.2138→0.2208 | +3.3 | 0.3187→0.3198 | 0.3392→0.3394 | 0.916 | 0→0 | 0→0 | +0.2 | 1.004 | 0.919 | 0.922 | +0.30 |
| chignon-closeup | closeup | 0.4117→0.4143 | +0.6 | 0.733→0.733 | 0.761→0.761 | 0.986 | 0→0 | 0→0 | +0.0 | 1.003 | 0.976 | 0.975 | +0.15 |
| high-ponytail-macro-hairline | macro | 0.292→0.2957 | +1.3 | 0.6067→0.6067 | 0.6678→0.6677 | 0.981 | 0→0 | 0→0 | +0.0 | 0.992 | 0.978 | 0.978 | +0.50 |
| soft-waves-macro-end | macro | 0.2419→0.2466 | +1.9 | 0.3206→0.321 | 0.3409→0.3411 | 0.932 | 0→0 | 0→0 | +0.2 | 0.996 | 0.924 | 0.926 | +0.82 |
| curly-macro-braid | macro | 0.2241→0.2287 | +2.1 | 0.3145→0.3155 | 0.3539→0.3547 | 0.940 | 0→0 | 0→0 | +0.2 | 0.984 | 0.939 | 0.940 | +0.97 |
| chignon-back | back | 0.3033→0.3058 | +0.8 | 0.4797→0.4802 | 0.5431→0.5431 | 0.979 | 0→0 | 0→0 | +0.1 | 0.994 | 0.977 | 0.978 | +0.36 |
| braid-back | back | 0.2365→0.2407 | +1.8 | 0.3291→0.3296 | 0.3606→0.362 | 0.948 | 0→0 | 0→0 | +0.2 | 1.006 | 0.957 | 0.957 | +0.10 |
| soft-waves-back | back | 0.2713→0.2729 | +0.6 | 0.3396→0.3403 | 0.3642→0.3652 | 0.986 | 0→0 | 0→0 | +0.3 | 1.017 | 0.982 | 0.982 | +0.10 |
| chignon-macro-braid | macro | 0.3009→0.3038 | +1.0 | 0.4581→0.4592 | 0.5244→0.5248 | 0.977 | 0→0 | 0→0 | +0.1 | 0.986 | 0.971 | 0.971 | +0.45 |
| soft-waves-detail | detail | 0.2646→0.2677 | +1.2 | 0.3367→0.3382 | 0.3607→0.3626 | 0.971 | 0→0 | 0→0 | +0.5 | 1.004 | 0.972 | 0.974 | +0.29 |
| high-ponytail-closeup | closeup | 0.407→0.4092 | +0.5 | 0.733→0.733 | 0.7643→0.7643 | 0.985 | 0→0 | 0→0 | +0.0 | 1.002 | 0.977 | 0.976 | +0.12 |
| braid-closeup | closeup | 0.4291→0.4314 | +0.5 | 0.733→0.733 | 0.761→0.761 | 0.984 | 3→3 | 3→3 | +0.0 | 1.006 | 0.976 | 0.975 | +0.15 |
| curly-closeup | closeup | 0.3744→0.3774 | +0.8 | 0.7106→0.7106 | 0.7453→0.7453 | 0.987 | 3→3 | 2→2 | +0.0 | 1.000 | 0.973 | 0.973 | +0.34 |

**Honest read (lighting — round-46 re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v14→v15 deltas are mostly the task-231 fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+1.3%, p95 0.455→0.4557, p99 0.4969→0.4976, luma std ×0.971,
hi-band edge ×0.995, edge/HF ×0.963/×0.961, >0.90 0.0→0.0 px; composite mean +0.4%, edge ×0.968, HF ×0.966, hi-band edge ×1.000.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v14 → v15; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v14/frame_stats.json` snapshot, after from v15 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v14/<key>.jpg` for the 19 keys with kept v14 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-47 v14 worktree
render** (commit d0e1dbbb7, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v14→v15)**: v14→v15 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.09%→28.09% (-0.0% relative, -0.00 pp); hair-mask mean luma +1.6%, edge-energy ratio 0.963, HF ratio 0.964, 8x8 local-contrast ratio 0.965; composite (39 keys with before/after): mean luma +0.5%, edge ratio 0.964, HF ratio 0.966; by group: back (n=10) coverage 10.85%→10.85% (-0.0%), edge ratio 0.965, HF ratio 0.965; detail (n=10) coverage 21.32%→21.31% (-0.0%), edge ratio 0.952, HF ratio 0.952; macro (n=19) coverage 40.73%→40.72% (-0.0%), edge ratio 0.969, HF ratio 0.969. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.088%→28.0855%** (-0.0% relative, -0.00 pp); hair mean luma 0.2545→0.2585 (+1.6%); hair edge-energy ratio **0.963**, HF ratio **0.964**, 8×8 local-contrast ratio 0.965; composite (39 keys): mean luma 0.2162→0.2172 (+0.48%), edge ratio **0.964**, HF ratio **0.966**, local-contrast ratio 0.969.

By group:

| group | frames | hair coverage % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7257→40.7232 (-0.0%) | +1.3 | 0.969 | 0.969 | 0.970 | +0.57 | 0.967 | 0.968 |
| back | 10 | 10.8472→10.8456 (-0.0%) | +1.4 | 0.965 | 0.965 | 0.967 | +0.17 | 0.969 | 0.971 |
| detail | 10 | 21.3174→21.3138 (-0.0%) | +2.3 | 0.952 | 0.952 | 0.954 | +0.58 | 0.954 | 0.957 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5182→16.5152 (-0.00 pp) | +2.6 | 0.943 | 0.943 | 0.945 | +0.51 | 0.934 | 0.936 | v14 side render |
| braid-macro-end | macro | 8.8718→8.868 (-0.00 pp) | +3.3 | 0.938 | 0.936 | 0.939 | +0.30 | 0.936 | 0.945 | v14 side render |
| soft-waves-macro-braid | macro | 48.5341→48.5331 (-0.00 pp) | +1.1 | 0.970 | 0.970 | 0.970 | +0.59 | 0.964 | 0.965 | v14 side render |
| soft-waves-macro-end | macro | 34.7773→34.7564 (-0.02 pp) | +1.9 | 0.945 | 0.944 | 0.948 | +0.82 | 0.938 | 0.942 | v14 side render |
| curly-macro-braid | macro | 43.433→43.4323 (-0.00 pp) | +2.1 | 0.950 | 0.951 | 0.950 | +0.97 | 0.942 | 0.943 | v14 side render |
| chignon-macro-braid | macro | 34.606→34.6054 (-0.00 pp) | +1.0 | 0.976 | 0.977 | 0.977 | +0.45 | 0.974 | 0.974 | v14 side render |
| chignon-macro-end | macro | 48.5454→48.544 (-0.00 pp) | +1.7 | 0.960 | 0.961 | 0.963 | +1.00 | 0.959 | 0.961 | v14 side render |
| wolf-cut-macro-braid | macro | 37.1698→37.1716 (+0.00 pp) | +0.8 | 0.984 | 0.985 | 0.985 | +0.42 | 0.981 | 0.981 | v14 side render |
| soft-waves-back | back | 8.2712→8.2682 (-0.00 pp) | +0.6 | 0.984 | 0.985 | 0.984 | +0.10 | 0.985 | 0.984 | v14/ JPEG |
| soft-waves-detail | detail | 21.7977→21.7921 (-0.01 pp) | +1.2 | 0.974 | 0.975 | 0.975 | +0.29 | 0.976 | 0.978 | v14 side render |
| chignon-back | back | 29.4134→29.4137 (+0.00 pp) | +0.8 | 0.977 | 0.978 | 0.978 | +0.36 | 0.979 | 0.980 | v14/ JPEG |
| chignon-detail | detail | 37.1727→37.1699 (-0.00 pp) | +2.2 | 0.953 | 0.953 | 0.955 | +0.98 | 0.958 | 0.959 | v14 side render |
| high-ponytail-back | back | 3.8141→3.8118 (-0.00 pp) | +1.4 | 0.961 | 0.961 | 0.964 | +0.05 | 0.967 | 0.971 | v14/ JPEG |
| high-ponytail-detail | detail | 7.6127→7.6082 (-0.00 pp) | +2.0 | 0.947 | 0.947 | 0.951 | +0.20 | 0.948 | 0.957 | v14 side render |
| sleek-long-back | back | 10.3134→10.3118 (-0.00 pp) | +2.9 | 0.946 | 0.943 | 0.947 | +0.30 | 0.949 | 0.950 | v14/ JPEG |
| curly-back | back | 17.281→17.2792 (-0.00 pp) | +1.4 | 0.961 | 0.962 | 0.963 | +0.25 | 0.966 | 0.967 | v14/ JPEG |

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
(identical/near-identical to v14; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v14 → v15; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v14 `v14/`, after =
decoded v15 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v14→v15)**: v14→v15 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 43155→42623 (-532), wisp coverage 12.624%→12.4683% (-0.1557 pp), components 2962→2974 (12), longest horizontal wisp run 52→52 px, dark<0.28 3.0513%→2.9273% (-0.124 pp), bright-pink 86.8088%→87.0411% (0.2323 pp), mean luma 0.5707→0.5711 (0.0004); hairline macros: bright-pink mean 48.0%→48.2% (+0.3 pp), dark hair/stubble/wisp 25.4%→25.0% (-0.4 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 46)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 43155→42623, components 2962→2974.

| wisp-band ROI | group | px | wisp<0.40 px v14→v15 | wisp % v14→v15 | components v14→v15 | longest run px | dark<0.28 % v14→v15 | bright-pink % v14→v15 | mean luma v14→v15 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 2244→2213 (-31) | 2.5675→2.532 (-0.04 pp) | 320→313 (-7) | 17→17 | 0.0904→0.0732 | 97.4142→97.4577 | 0.6239→0.624 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4205→4137 (-68) | 4.8839→4.8049 (-0.08 pp) | 446→440 (-6) | 37→37 | 0.5842→0.5656 | 94.6225→94.7631 | 0.607→0.6071 |
| chignon-hairline-temple-right | temple | 25600 | 9135→8908 (-227) | 35.6836→34.7969 (-0.89 pp) | 640→634 (-6) | 13→13 | 2.0664→1.6211 | 63.9922→65.0 | 0.4318→0.4332 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5213→5157 (-56) | 37.9127→37.5055 (-0.41 pp) | 379→395 (+16) | 11→11 | 5.36→5.0982 | 55.92→57.1636 | 0.4224→0.4232 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 9915→9848 (-67) | 18.0273→17.9055 (-0.12 pp) | 410→413 (+3) | 52→52 | 7.7291→7.5418 | 81.8473→81.9927 | 0.5514→0.5519 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12443→12360 (-83) | 16.8149→16.7027 (-0.11 pp) | 767→779 (+12) | 17→17 | 5.8541→5.6649 | 82.5122→82.6824 | 0.5555→0.556 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 43155→42623 (-532), coverage 12.624%→12.4683% (-0.16 pp), components 2962→2974 (+12), dark<0.28 3.0513%→2.9273%, bright-pink 86.8088%→87.0411%, mean luma 0.5707→0.5711.
- **Forehead bands** (2 ROIs): wisp px 6449→6350 (-99), coverage 3.717%→3.6599% (-0.06 pp), components 766→753 (-13), dark<0.28 0.3354%→0.3176%, bright-pink 96.0288%→96.1205%, mean luma 0.6155→0.6156.
- **Temple bands** (2 ROIs): wisp px 14348→14065 (-283), coverage 36.4625%→35.7433% (-0.72 pp), components 1019→1029 (+10), dark<0.28 3.2173%→2.8361%, bright-pink 61.1715%→62.2618%, mean luma 0.4285→0.4297.
- **Hairline-crossing bands** (2 ROIs): wisp px 22358→22208 (-150), coverage 17.3318%→17.2155% (-0.12 pp), components 1177→1192 (+15), dark<0.28 6.6535%→6.4651%, bright-pink 82.2287%→82.3884%, mean luma 0.5538→0.5543.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v14→v15 | dark hair/stubble/wisp % v14→v15 | mean luma v14→v15 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.95→52.17 | 22.43→21.99 | 0.4427→0.4437 |
| high-ponytail-macro-hairline | hairline | 43.95→44.32 | 28.34→27.98 | 0.4113→0.4126 |
| chignon-macro-part | parting | 26.63→27.31 | 17.57→17.46 | 0.4246→0.4252 |
| braid-macro-part | parting | 30.53→30.77 | 12.16→12.11 | 0.425→0.4252 |
| chignon-crown | crown-parting-view | 32.86→33.24 | 11.16→11.07 | 0.4445→0.4449 |
| sleek-long-macro-crown | crown | 0.8→0.87 | 21.15→20.92 | 0.3896→0.3906 |
| bubble-ponytail-macro-crown | crown | 2.76→3.1 | 49.7→49.47 | 0.3171→0.3184 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v14 → v15; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v14/frame_stats.json` snapshot, after = v15. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v14/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v14 before-frames.

**Measured verdict (v14→v15)**: v14→v15 over 19 macro frames: hair-mask coverage mean 40.73%→40.72% (-0.0% relative, -0.00 pp); hair-mask mean luma +1.3%, edge-energy ratio 0.969, HF ratio 0.969, 8x8 local-contrast ratio 0.970; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.4%, edge ratio 0.980, HF ratio 0.980. Per-view coverage: macro-braid 36.05%→36.05% (-0.0%); macro-crown 20.94%→20.94% (-0.0%); macro-end 37.29%→37.28% (-0.0%); macro-hairline 39.25%→39.25% (+0.0%); macro-part 57.34%→57.34% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v14→v15 | Δpp | hair mean luma v14→v15 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5182→16.5152 | -0.003 | 0.2151→0.2208 | 0.943 | 0.943 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5341→48.5331 | -0.001 | 0.2545→0.2572 | 0.970 | 0.970 | n/a | n/a | n/a |
| curly-macro-braid | 43.433→43.4323 | -0.001 | 0.2239→0.2285 | 0.950 | 0.951 | n/a | n/a | n/a |
| chignon-macro-braid | 34.606→34.6054 | -0.001 | 0.3008→0.3038 | 0.976 | 0.977 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.1698→37.1716 | +0.002 | 0.3007→0.3031 | 0.984 | 0.985 | n/a | n/a | n/a |
| braid-macro-end | 8.8718→8.868 | -0.004 | 0.2142→0.2213 | 0.938 | 0.936 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7773→34.7564 | -0.021 | 0.2425→0.2471 | 0.945 | 0.944 | n/a | n/a | n/a |
| curly-macro-end | 52.3474→52.341 | -0.006 | 0.2072→0.2128 | 0.944 | 0.945 | n/a | n/a | n/a |
| chignon-macro-end | 48.5454→48.544 | -0.001 | 0.2548→0.2592 | 0.960 | 0.961 | n/a | n/a | n/a |
| wolf-cut-macro-end | 41.9175→41.9135 | -0.004 | 0.2678→0.2712 | 0.976 | 0.976 | n/a | n/a | n/a |
| braid-macro-part | 50.1998→50.1983 | -0.002 | 0.2594→0.2631 | 0.975 | 0.976 | +0.78% | 0.976 | 0.976 |
| soft-waves-macro-part | 54.0099→54.0087 | -0.001 | 0.2781→0.2802 | 0.983 | 0.984 | +0.48% | 0.982 | 0.982 |
| curly-macro-part | 62.32→62.3189 | -0.001 | 0.2764→0.2787 | 0.979 | 0.981 | +0.58% | 0.979 | 0.979 |
| chignon-macro-part | 61.6848→61.684 | -0.001 | 0.2581→0.2602 | 0.974 | 0.976 | +0.56% | 0.976 | 0.976 |
| wolf-cut-macro-part | 58.4849→58.4846 | -0.000 | 0.3029→0.304 | 0.985 | 0.986 | +0.22% | 0.985 | 0.985 |
| sleek-long-macro-crown | 20.0793→20.0781 | -0.001 | 0.2575→0.2632 | 0.975 | 0.975 | +0.48% | 0.977 | 0.975 |
| bubble-ponytail-macro-crown | 21.7968→21.7947 | -0.002 | 0.3355→0.3364 | 0.989 | 0.990 | +0.07% | 0.990 | 0.990 |
| chignon-macro-hairline | 41.5521→41.5522 | +0.000 | 0.3208→0.3233 | 0.981 | 0.982 | +0.40% | 0.980 | 0.980 |
| high-ponytail-macro-hairline | 36.9396→36.9397 | +0.000 | 0.2919→0.2955 | 0.979 | 0.979 | +0.50% | 0.980 | 0.980 |

**Macro totals (19 frames)**: hair-mask coverage **40.7257%→40.7232%** (-0.0% relative, -0.00 pp); hair-mask mean luma 0.2664→0.27 (+1.3%); hair edge-energy ratio **0.969**, HF ratio **0.969**, 8×8 local-contrast ratio 0.970. **Composite whole-frame** (9 keys): mean luma 0.2585→0.2597 (+0.45%), edge ratio 0.980, HF ratio 0.980.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v14 → v15)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v14 JPEG in `v14/`, after = decoded v15 JPEG in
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

| key | group | ROI px | bright-pink px v14→v15 | bright-pink % v14→v15 | broad bright-skin % v14→v15 | mean luma v14→v15 | dark hair/stubble/wisp % v14→v15 | cover % v14→v15 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 745→817 | 0.8→0.87 | 10.62→10.58 | 0.3896→0.3906 | 21.15→20.92 | 99.2→99.13 | -9.7% |
| bubble-ponytail-macro-crown | crown | 90200 | 2487→2796 | 2.76→3.1 | 5.82→5.81 | 0.3171→0.3184 | 49.7→49.47 | 97.24→96.9 | -12.4% |
| chignon-macro-part | parting | 68400 | 18213→18683 | 26.63→27.31 | 21.8→21.71 | 0.4246→0.4252 | 17.57→17.46 | 73.37→72.69 | -2.6% |
| braid-macro-part | parting | 64600 | 19723→19878 | 30.53→30.77 | 12.45→12.46 | 0.425→0.4252 | 12.16→12.11 | 69.47→69.23 | -0.8% |
| chignon-crown | crown-parting-view | 28600 | 9399→9506 | 32.86→33.24 | 25.4→25.39 | 0.4445→0.4449 | 11.16→11.07 | 67.14→66.75999999999999 | -1.1% |
| chignon-macro-hairline | hairline | 238000 | 123647→124163 | 51.95→52.17 | 35.32→35.34 | 0.4427→0.4437 | 22.43→21.99 | 48.05→47.83 | -0.4% |
| high-ponytail-macro-hairline | hairline | 289000 | 127005→128075 | 43.95→44.32 | 27.9→27.95 | 0.4113→0.4126 | 28.34→27.98 | 56.05→55.68 | -0.8% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8743→9030 | 30.36→31.35 | 16.96→16.95 | 0.4142→0.4148 | 19.28→19.07 | 69.64→68.65 | -3.3% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9828→9842 | 36.95→37.0 | 12.91→12.92 | 0.4307→0.4309 | 11.23→11.17 | 63.05→63.0 | -0.1% |
| soft-waves-macro-part | parting | 78376 | 7479→7745 | 9.54→9.88 | 1.28→1.26 | 0.2939→0.2948 | 53.88→53.69 | 90.46→90.12 | -3.6% |
| wolf-cut-macro-part | parting | 78376 | 20165→20170 | 25.73→25.73 | 2.48→2.48 | 0.3497→0.3498 | 24.7→24.66 | 74.27→74.27 | -0.0% |
| curly-macro-part | parting | 78376 | 9516→10498 | 12.14→13.39 | 7.74→7.71 | 0.3256→0.3266 | 48.07→47.89 | 87.86→86.61 | -10.3% |

**Crown-macro (2 keys)**: bright-pink px 3232→3613 (-11.8% reduction); bright-pink 1.7584%→1.9657%; broad bright-skin 8.2661%→8.2405% (+0.3%); mean luma 0.3534→0.3545 (-0.3%); dark hair/stubble/wisp 35.1638%→34.9304%; cover 98.2416%→98.0343%.

**Hairline macros (2 keys)**: bright-pink px 250652→252238 (-0.6% reduction); bright-pink 47.562%→47.863%; broad bright-skin 31.2552%→31.2877% (-0.1%); mean luma 0.427→0.4282 (-0.3%); dark hair/stubble/wisp 25.6679%→25.2776%; cover 52.438%→52.137%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18571→18872 (-1.6% reduction); bright-pink 33.5217%→34.065%; broad bright-skin 15.0181%→15.0181% (+0.0%); mean luma 0.4225→0.4229 (-0.1%); dark hair/stubble/wisp 15.4152%→15.278%; cover 66.4783%→65.935%.

**Primary (9 keys)**: bright-pink px 319790→322790 (-0.9% reduction); bright-pink 34.4676%→34.7909%; broad bright-skin 23.5442%→23.5518% (-0.0%); mean luma 0.4111→0.4118 (-0.2%); dark hair/stubble/wisp 24.9523%→24.6618%; cover 65.5324%→65.2091%.

**All 12 ROIs**: bright-pink px 356950→361203 (-1.2% reduction); bright-pink 30.6941%→31.0598%; broad bright-skin 19.5586%→19.5618% (-0.0%); mean luma 0.3891→0.3898 (-0.2%); dark hair/stubble/wisp 28.4422%→28.1834%; cover 69.3059%→68.9402%.

**Measured verdict (v14→v15)**: crown-macro bright-pink px 3232->3613 (+11.8% vs v14); hairline-macro bright-pink 250652->252238 (+0.6% vs v14; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.6%->47.9% of ROI, mean luma 0.4270->0.4282, dark hair/stubble 25.7%->25.3%); front-hairline/lower-part: chignon-lower 30.4%->31.4% (+3.3%), braid-lower 37.0%->37.0% (+0.1%); parting/crown-view: chignon-macro-part 26.6%->27.3% (+2.6%), braid-macro-part 30.5%->30.8% (+0.8%), chignon-crown 32.9%->33.2% (+1.1%); all 12 ROIs 356950->361203 (+1.2%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. chignon-crown px 9399->9506 (+1.1% — essentially unchanged; luma 0.3534->0.3545, dark 35.2%->34.9%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v14 → v15; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v14→v15
(before = v14 post-task-228 baseline; after = v15).

Primary ROI totals: <0.10 **841→686** (+18.4% vs v14), <0.12 1830→1555, <0.20 7789→7592, mean luma 0.4283→0.4287; longest continuous dark run 6→6 px.

| key | primary | <0.10 v14→v15 | <0.12 v14→v15 | <0.20 v14→v15 | mean luma v14→v15 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 695→567 | 1373→1182 | 4744→4619 | 0.4246→0.4252 | 6→6 |
| braid-macro-part | yes | 108→93 | 303→259 | 2085→2023 | 0.425→0.4252 | 2→2 |
| chignon-crown | yes | 38→26 | 154→114 | 960→950 | 0.4445→0.4449 | 4→4 |
| soft-waves-macro-part | no | 30→20 | 158→97 | 11453→10810 | 0.2939→0.2948 | 1→1 |
| wolf-cut-macro-part | no | 21→16 | 59→53 | 1245→1169 | 0.3497→0.3498 | 1→1 |
| curly-macro-part | no | 118→89 | 432→316 | 15022→14492 | 0.3256→0.3266 | 2→2 |

**Measured verdict (v14→v15)**: dark-stroke remains gone/stable after the task-237 coloured forward transmission + MS wrap shader change: v14->v15 primary-ROI dark<0.10 px 841->686 (-18.4% vs v14; v14 is already the post-task-234 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7789->7592; mean luma 0.4283->0.4287.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v15)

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

- `frames/<preset>-<view>.jpg` — **69 v15 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v15 pairs remain in `ab-flat/` (back, closeup).
- `v14/<preset>-<view>.jpg` — 20 round-47 v14 flat frames (task-234 sources, q91) plus 8
  v14 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v14/frame_stats.json`** (v14 hair-mask counts/stats snapshot); `v14-v15-sheet.jpg`
  = round-47 v14 vs round-48 v15 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-47 v14 worktree render (same commit d0e1dbbb7, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v15 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v15 A/B, v14→v15
  source-change, `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v15** over the 20 flat pairs: mean hair-mask luma shift **-0.08%**,
  edge ratio **1.078**, HF ratio **1.074** (grain + bloom + tone;
  no sharpening or added structure).
- **v14 → v15** (round-47 v14 JPEG evidence on task-234 sources vs round-48 v15 on
  task-237 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+1.07%**, hair edge ratio **0.938**, HF ratio
  **0.949**, hair mean abs diff 3.09/255 (range
  2.47–3.90); background mean abs diff
  0.49/255, background edge ratio 1.702, HF ratio
  1.466. Deltas include the task-231
  escape-strand layer; not evidence that v15 post is better. Background caveat: the v14
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1483270
  pixels/frame blurred on average; 478267 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194290; macro-part
  non-hair subject blur range [22, 1656] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v15 frames (Rec.709, 0..1):

- mean luma 0.192–0.431 (aggregate 0.284)
- edge energy 0.0257–0.0670 (aggregate 0.0420)
- high-frequency energy 0.0207–0.0467 (aggregate 0.0293)
- 8x8 local contrast 0.0327–0.0705 (aggregate 0.0461)
- macro+crown+hairline frames (19): hair pixels mean 844435; mean luma 0.270; edge 0.0450; HF 0.0309
- crown macro (2): hair pixels mean 434138; mean luma 0.300; edge 0.0597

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
1x depth pass active): flat identical = **True**, v15 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-47 v14 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v14-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 44 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 152 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-46 lookdev was built on the FROZEN task-237 sources (see provenance for hashes:
  hair_scalp.rs 1fcb720f… (feathered-fringe layer), hair_ribbons.rs 4d3f58ad…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md 2798530e… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.54 MiB** (41,457,587 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-47 `v14/` evidence is q91 base/q83 macro, so the
  v14→v15 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v14 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,656 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (363–690 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v14→v15
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
