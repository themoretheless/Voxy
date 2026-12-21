# Hair studio look-dev v7 — crown/parting scalp-coverage diagnostics, crown macro set, honest rubric (task-214, round 40)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 40 (v7) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp), rebuilds on the
> frozen **task-213** sources (crown/whorl stubble density + scalp occlusion/tint fix; the
> round-39 body-skin UV/atlas + eye-branch dark-zigzag fix is retained and hair geometry
> is unchanged from task-210), and adds **objective crown/parting scalp-coverage
> diagnostics** (`scalp_coverage`: fixed ROIs on the 2 crown macros + 5 macro-part frames
> + chignon-crown; bright-pink/skin px & %, mean luma, dark hair/stubble coverage, v6/ vs
> v7 decoded JPEGs). It also checks that the **dark-stroke fix is still in place**
> (`dark_stroke`: v6→v7 non-regression; v6 is the post-fix baseline; the v5 pre-fix
> baseline is kept in the rubric history). Round-38/39 source polish is unchanged from
> the corrected notes; the 4+4 reference boards are unchanged. Round-39 v6 evidence is
> kept in `v6/`; `v6-v7-sheet.jpg` is a **JPEG-domain source-change before/after, not a
> post A/B** (same quality settings). Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v7 (round 40)

- **Crown/whorl + scalp fix (task-213, source-only)**: denser crown/whorl stubble and a
  scalp occlusion/tint treatment to reduce the bright pink crown/parting patches exposed
  by the round-39 crown macros (see `docs/hair-ribbons.md` Round-40 section for the exact
  source change and measured claim). The shipped v7 frames are measured objectively
  below — **crown patch: reduced, not fixed**; the rubric states the remaining patches.
- **NEW `scalp_coverage` diagnostics** in `metrics.json` / `summary.json`: fixed pixel
  ROIs at 1920x1080 over the crown/parting patches; classes on display-referred sRGB
  (0..1): **`pink_bright` (PRIMARY, bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (red/pink dominance + low blue ratio + bright; excludes
  neutral/brown hair highlights and dark rootlets); **`skin_bright` (broad sensitivity)** =
  luma≥0.55 & warm (R−B≥0.06, R≥G) & saturation≤0.45 (also catches bright hair highlights);
  `dark_hair` = luma<0.28 (dark hair/stubble coverage); `mid` = remainder;
  `hair_stubble_cover_pct` = 100−pink_bright_pct (non-bright-pink rest = hair/stubble/
  shadow; NOT a claim of real follicle coverage). before = decoded round-39 v6 JPEG in
  `v6/`, after = decoded round-40 v7 JPEG in `frames/` (both JPEG-decoded, same decoder).
- **Counts unchanged: 67 frames** = 50 base + 15 macro (5 presets x 3) + 2 crown macro
  (`sleek-long-macro-crown`, `bubble-ponytail-macro-crown`). No extra crown macro was
  added in round 40: the fixed ROI set already covers 2 crown macros + 5 macro-part +
  chignon-crown (8 keys), and the budget/scope stayed with 67 frames.
- **v6-before in `v6/` + `v6-v7-sheet.jpg`**: 28 round-39 v6 frames (20 flat + 8
  scalp/dark-stroke diagnostic) on task-210 sources, q91 base/q83 macro; v7 is q91
  base/q83 macro too (same quality settings) → JPEG-domain source-change comparison,
  not a post A/B.
- **Dark stroke still gone / non-regression**: v6→v7 primary-ROI dark<0.10 px
  968→1035; far below the v5 pre-fix baseline
  8,085 (round-39 v5→v6: 8,085→968). The body-skin UV/atlas + eye-branch fix (task-210)
  is retained; round-40's crown/stubble/scalp change does not reintroduce the zigzag.
- **Round-38/39 source polish unchanged from the corrected notes** (visual effects were
  modest; verifier38 measurements): soft tip alpha **works** but recedes visible ends
  (hair-mask coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7%
  frame height); 6-sub-fibre braid **subtle** (hair MAD 0.97/255, 4.1% px >8; still
  twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49% px >8; long
  straight criss-cross strips remain essentially unchanged; displacement can reach
  ~1.38× amplitude); the round-38 dark-stroke mitigation attempt was not visibly reduced
  — the shipped v4→v5 frames do not show the claimed reduction and the dark core was at least as dark/wide as v4 (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38)
  — superseded by the task-210 root-cause fix. **Round-37 stubble v2 (baseline before
  task-213)**: 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter **±0.55 mm/axis**
  primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal
  lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0; 2,157 scalp
  triangles / 0.03258 m². **Task-213 changes**: STUB_TARGET 5,600→7,000; crown/whorl priority
  two-scale +4.6 (whorl 18–66 mm) +2.0 core (≤30 mm), whorl-radial variation, crown lengths to
  7.0 mm, seam weight 3.4→1.4; scalp root shadow blend in female_material.wgsl. The pink band
  of scalp is now reduced by the task-213 scalp occlusion/tint (see table), not gone.
  The 6-sub-fibre braid and flyaway restraint have a subtle visual effect: the visual change is subtle at review scale; the braid is still a twisted ribbon bundle and the long straight criss-cross strips remain essentially unchanged.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/67 frames report
  blurred hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`)
  blur only the empty clear-colour gradient (no real backdrop); `macro-part`,
  `macro-crown` and base head/backdrop views have a real backdrop. `macro-part`
  non-hair subject blur is 0–149 px (head/scalp essentially sharp); `macro-crown` is
  head-included so the far head rim/torso is defocused.
- **No new post parameters, no new lights/material controls, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–39.

## Crown/parting scalp-coverage diagnostics (objective, v6 → v7)

ROIs (1920x1080): sleek-long-macro-crown (780,480,1040,840); bubble-ponytail-macro-crown (800,440,1020,850);
chignon-macro-part (560,880,920,1070); braid-macro-part (520,860,900,1030);
soft-waves/wolf-cut/curly-macro-part (518,864,922,1058); chignon-crown
(740,700,960,830). Crown-macro ROIs are inside the hair/scalp (exclude arms/backdrop);
macro-part/chignon-crown ROIs match `dark_stroke`. `before` = decoded v6 JPEG in
`v6/`, `after` = decoded v7 JPEG in `frames/` (both JPEG domain; no mixed raw/JPEG).

**Task-213 context**: Round-40 task-213 fix (3 files; no new controls/schema/presets; hair guide topology unchanged): (1) hair_scalp.rs - STUB_TARGET 5,600->7,000 (budget 6,500-7,500; candidates 12k->16k); crown/whorl priority raised to two-scale +4.6 (whorl d 18-66 mm) + 2.0 core (d<=30 mm); seam weight 3.4->1.4 (hard falloff 0.060->0.055; keeps ~2,480 seam stubs to protect the dark-stroke ROI); clusters bias 2-3 stubs near whorl; whorl-radial variation (inside whorl blend sweep 80% toward hash-chosen radial+swirl); length 1.2-7.0 mm with crown bias; new test crown_stubble_is_denser_tighter_and_whorl_radial. (2) female_material.wgsl - Round-40 scalp root shadow: restricted mask (whorl/top cap y>0.79 + narrow centre-part band |x|<0.03, z 0.02-0.112, y>0.756) blends skin colour toward a fixed shadowed hair-bearing tone (0.285,0.23,0.185) (mix 0.92*shadow) instead of multiplying, so bright pink scalp darkens/desaturates while already-dark contact pixels are not pushed below the dark threshold (no black band); crown shadow 1.0, cap 0.70, part 0.85; face/forehead below hairline, eyes/brows untouched. (3) hair_ribbons.rs - tests only; density.rs unchanged (contact cap 20/96 kept); hair_generator 18f30811/wgsl c5c71dec/female_hair 47d379c4 unchanged. Generator quick frozen A/B (q93, own crown ROIs 840,400-1120,800 / 840,500-1120,900, pink mask R>0.48 & R-G>0.07 & G-B>0.045 & B/R<0.80 & L>0.40 & G/R<0.88): sleek-long crown pink 38.5%->4.4% (-88.5%), luma 0.358->0.358; bubble-ponytail 23.9%->10.4% (-56.3%), luma 0.332->0.325; chignon-macro-part pink 67.0%->56.6% (-15.5%), luma 0.465->0.444; braid 64.3%->51.9% (-19.3%), luma 0.457->0.439; dark-stroke guard chignon <0.10 816->786, braid 133->179 (no rope), crown <0.20 5539->3948, braid <0.20 2827->2151; closeup MAD chignon 0.21 / soft-waves 0.06. Residuals: some pink at lower front hairline; crown/parting still stylised; 0/8. This lookdev block measures the shipped v7 frames with its own documented ROIs/classes (independent of the generator quick ROIs/mask).

| key | group | ROI px | bright-pink px v6→v7 | bright-pink % v6→v7 | broad bright-skin % v6→v7 | mean luma v6→v7 | dark hair/stubble % v6→v7 | cover % v6→v7 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 43080→7437 | 46.03→7.95 | 15.81→11.15 | 0.4013→0.3955 | 21.74→21.41 | 53.97→92.05 | 82.7% |
| bubble-ponytail-macro-crown | crown | 90200 | 20348→6979 | 22.56→7.74 | 8.97→5.7 | 0.3207→0.3145 | 51.95→52.31 | 77.44→92.26 | 65.7% |
| chignon-macro-part | parting | 68400 | 45852→38746 | 67.04→56.65 | 43.24→14.98 | 0.4651→0.4443 | 15.92→14.05 | 32.959999999999994→43.35 | 15.5% |
| braid-macro-part | parting | 64600 | 41514→33496 | 64.26→51.85 | 30.67→12.74 | 0.4567→0.4388 | 11.09→10.04 | 35.739999999999995→48.15 | 19.3% |
| chignon-crown | crown-parting-view | 28600 | 19799→15642 | 69.23→54.69 | 41.02→33.0 | 0.4834→0.4597 | 11.3→10.17 | 30.769999999999996→45.31 | 21.0% |
| soft-waves-macro-part | parting | 78376 | 15408→10554 | 19.66→13.47 | 4.23→1.77 | 0.3077→0.2976 | 50.65→52.65 | 80.34→86.53 | 31.5% |
| wolf-cut-macro-part | parting | 78376 | 17931→17311 | 22.88→22.09 | 3.8→3.21 | 0.3398→0.3391 | 30.81→30.67 | 77.12→77.91 | 3.5% |
| curly-macro-part | parting | 78376 | 27976→20791 | 35.69→26.53 | 18.07→6.16 | 0.3509→0.3355 | 45.38→46.43 | 64.31→73.47 | 25.7% |

**Crown-macro (2 keys, primary target)**: bright-pink px 63428→14416 (+77.3% reduction); bright-pink 34.5092%→7.8433%; broad bright-skin 12.4543%→8.4706% (+32.0%); mean luma 0.361→0.355 (+1.7%); dark hair/stubble 36.5642%→36.5734%; cover 65.4908%→92.1567%.

**Primary (5 keys)**: bright-pink px 170593→102300 (+40.0% reduction); bright-pink 49.39%→29.6178%; broad bright-skin 24.3243%→12.5903% (+48.2%); mean luma 0.4254→0.4106 (+3.5%); dark hair/stubble 25.6199%→24.9638%; cover 50.61%→70.3822%.

**All 8 ROIs**: bright-pink px 231908→150956 (+34.9% reduction); bright-pink 39.9478%→26.0032%; broad bright-skin 17.9969%→8.9949% (+50.0%); mean luma 0.3907→0.3781 (+3.2%); dark hair/stubble 32.3678%→32.3692%; cover 60.0522%→73.9968%.

**Measured verdict (v6→v7)**: crown-macro bright-pink px 63428->14416 (77.3% lower; task-213 target >=40-60% met on this ROI/class); bright-pink 34.5%->7.8% of ROI; broad bright-skin (luma>=0.55) 12.5%->8.5% (+32.0% lower; also catches bright hair highlights); mean luma 0.3610->0.3550; dark hair/stubble 36.6%->36.6%; cover 65.5%->92.2%. Parting/crown-view pink-bright: chignon-macro-part +15.5%, braid-macro-part +19.3%, chignon-crown +21.0% (modest; residual pink at lower front hairline). All 8 ROIs: 231908->150956 (+34.9%)..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
bright-pink class is a **coverage proxy** (a red/pink chroma + luma mask tuned to separate
bright scalp from neutral/brown hair highlights), not a skin segmentation; the broad
`skin_bright` sensitivity class also catches bright hair highlights, which is why its
crown reduction is smaller than the bright-pink one. The crown patch is **reduced, not fixed**:
scalp/stubble gaps and mannequin skin remain visible in the crown macros; parting pink
bands drop only modestly (residual pink at the lower front hairline).

## Dark-stroke stability diagnostics (v6 → v7; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading on top); with ALL ribbons+stubble hidden (`R39_HIDE=all`)
the band persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex
guard on the eye branch + clamped `skin_texel` fallback in `female_material.wgsl`;
contact absorption cap 20/96 in `hair_ribbons/density.rs`; old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25 (the earlier ~0.06 quote was the unreachable 1−120/128 clamp value); new floor 1−20/128 = **0.84375**) brought the decoded-JPEG
primary-ROI dark<0.10 count from **8,085 → 968 (−88.0%)** (chignon-macro-part
4,366→813; braid-macro-part 2,777→132; chignon-crown 942→23). Round 40 keeps that fix
and checks non-regression: `before` = v6 (post-fix baseline), `after` = v7; primary
ROI totals <0.10 dark px
**968→1035** (-6.9% vs v6),
<0.12 2212→2118, <0.20 9592→6999, mean luma 0.465→0.4448.

| key | primary | <0.10 v6→v7 | <0.12 v6→v7 | <0.20 v6→v7 | mean luma v6→v7 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 813→787 | 1715→1453 | 5538→3946 | 0.4651→0.4443 | 5→7 |
| braid-macro-part | yes | 132→179 | 366→447 | 2826→2152 | 0.4567→0.4388 | 2→2 |
| chignon-crown | yes | 23→69 | 131→218 | 1228→901 | 0.4834→0.4597 | 1→2 |
| soft-waves-macro-part | no | 66→36 | 238→168 | 11099→11797 | 0.3077→0.2976 | 2→1 |
| wolf-cut-macro-part | no | 20→12 | 48→28 | 1627→1460 | 0.3398→0.3391 | 2→1 |
| curly-macro-part | no | 209→164 | 579→485 | 14013→14642 | 0.3509→0.3355 | 3→3 |

**Longest continuous dark run** (primary ROIs): 5→7 px before→after; a continuous black band/rope would produce long runs — short runs mean the remaining dark<0.10 pixels are stubble dashes/rootlets. Counts can rise slightly when stubble gets denser; the **no new black band** check is the run length, not only the count.
**Measured verdict (v6→v7)**: dark-stroke remains gone/stable after the task-213 crown/stubble/scalp-occlusion change: v6->v7 primary-ROI dark<0.10 px 968->1035 (+6.9% vs v6; v6 is already the post-task-210 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 5->7 px (short stubble dashes, no new black band); dark<0.20 9592->6999; mean luma 0.4650->0.4448.

The dark zigzag remains gone; remaining dark px in the stroke ROIs are legitimate dark
stubble/rootlets + residual. No −100% claim; no new black band.

## Crown macro views (`macro-crown`)

`sleek-long-macro-crown` and `bubble-ponytail-macro-crown`: 24 deg, head-included top
view of the crown/whorl (camera ~0.65 m, fitted on a wider crown head box);
`crown-contact-sheet.jpg` shows both. Round 39 exposed the remaining crown patches;
round 40 adds denser crown/whorl stubble + scalp occlusion/tint: the bright pink
crown/parting patches are reduced (numbers above) but **not fixed** — scalp/stubble
gaps and mannequin skin remain visible. The dark zigzag is gone (see above).

## What is here

- `frames/<preset>-<view>.jpg` — **67 v7 frames** (50 base + 15 macro +
  2 crown macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91 (macro/crown q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v7 pairs (back, closeup).
- `v6/<preset>-<view>.jpg` — 20 round-39 v6 flat frames (task-210 sources, q91) plus 8
  v6 scalp/dark-stroke diagnostic frames (sleek-long-macro-crown,
  bubble-ponytail-macro-crown, chignon-macro-part, braid-macro-part, chignon-crown,
  soft-waves-macro-part, wolf-cut-macro-part, curly-macro-part); `v6-v7-sheet.jpg` =
  round-39 v6 vs round-40 v7 pairs (JPEG-domain source-change comparison; same q91/q83
  settings; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — 6 keys: braid-closeup, braid-macro-braid, soft-waves-macro-end, chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v7 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v7 A/B, v6→v7
  source-change, `dark_stroke` (v6→v7 non-regression), `scalp_coverage` (v6→v7
  bright-skin/luma/coverage), macro/crown aggregates, DOF proof, bloom/halation,
  determinism, post params, face path + skin verification, reference records.
  `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip
cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Crown macro: `macro-crown` (head-included top view of crown/whorl) for `sleek-long`
and `bubble-ponytail`. Macro/crown cameras 0.27–0.72 m at 24 deg; macro-part/crown
head-included, macro-braid/end hair-only.

Reference photos and layout unchanged from round 38; composite boards regenerated from v7 renders (6/8 differ only in the left render panel; right reference panels identical): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v7** over the 20 flat pairs: mean hair-mask luma shift **+0.66%**,
  edge ratio **1.063**, HF ratio **1.059** (grain + bloom + tone;
  no sharpening or added structure).
- **v6 → v7** (round-39 v6 JPEG evidence on task-210 sources vs round-40 v7 on task-213
  sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.11%**, hair edge ratio **0.966**, HF ratio
  **0.980**, hair mean abs diff 3.14/255 (range
  2.51–3.83); background mean abs diff
  0.47/255, background edge ratio 1.942, HF ratio
  1.603. Deltas include the task-213 crown/whorl stubble +
  scalp occlusion/tint source changes; they are not evidence that v7 post is better.
  Background caveat: the v6 defocused backdrop edge energy is only ~0.00027, so the
  background edge ratio is noisy (per-view up to ~3.1× on back views); absolute v7
  background edge energy stays ≤0.001 vs hair 0.03–0.07 and background mean abs diff is
  only 0.48/255 — no backdrop change, descriptive only.
- **DOF integrity**: 67/67 frames report 0 hair pixels blurred; 1503182
  pixels/frame blurred on average; 560406 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 202232; macro-part
  non-hair subject blur range [0, 149] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 67 v7 frames (Rec.709, 0..1):

- mean luma 0.180–0.440 (aggregate 0.274)
- edge energy 0.0288–0.0751 (aggregate 0.0452)
- high-frequency energy 0.0209–0.0516 (aggregate 0.0316)
- 8x8 local contrast 0.0360–0.0742 (aggregate 0.0506)
- macro+crown frames (17): hair pixels mean 841700; mean luma 0.257; edge 0.0471; HF 0.0324
- crown macro (2): hair pixels mean 414080; mean luma 0.282; edge 0.0639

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
1x depth pass active): flat identical = **True**, v7 studio identical =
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

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 42 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 149 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-40 lookdev was built on the FROZEN task-213 sources (see provenance for hashes:
  hair_scalp.rs 0a3a8c4f…, hair_ribbons.rs 9f334055…, hair_ribbons/density.rs 4c496efd…,
  hair_ribbons.wgsl c5c71dec…, female_material.wgsl 061c1ff5…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md 0baec1e5… — includes the round-36/37/38/39/40 lookdev addenda).
  The full 46-preset gallery rebuild is task-213's own evidence; this directory is the
  selected studio look-dev refresh. task-213 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **38.18 MiB** (40,030,466 bytes; budget
  37–40 MiB, task-214 target <= ~40 MiB, prefer 37–39).
- Files are JPEG (base frames q91, macro/crown frames q83, sheets q92, reference boards q91,
  DOF diagnostics q90); round-39 `v6/` evidence is q91 base/q83 macro, so the v6→v7
  comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-40 crown/scalp changes
  cannot make the geometry, optics or head photographic.
- **Crown/parting patch: reduced, not fixed** (numbers above). The scalp still shows
  smooth pink patches and stubble dashes that cover only part; the `scalp_coverage`
  bright-skin class is a coverage proxy (also catches bright hair highlights in the
  ROI), not a skin segmentation; no perceptual score.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros blur only the
  clear-colour gradient; macro-part head/scalp essentially sharp (0–149 px); crown macro
  is head-included (far head rim/torso defocused).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–39.
- **Macro/crown views are honest close-ups, not a fix**: they expose the stubble dashes,
  strand striping, pale tips, fringe roots, the still-visible pink band of scalp with
  dashes over it, remaining crown patches (`macro-crown`), and mannequin skin. The
  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch
  artifact, not hair — is fixed by task-210 (v6→v7 non-regression above); a faint tonal
  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the
  tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
