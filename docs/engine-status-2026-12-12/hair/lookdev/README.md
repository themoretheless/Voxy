# Hair studio look-dev v11 — escape-strand geometry evidence, silhouette/strand diagnostics, honest rubric (task-226, round 44)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 44 (v11) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-225** sources: a new **real-geometry escape-strand layer** of loose
> mid-guide-anchored strands (~1,200–1,800 strands; 15–45 mm, radius 0.04–0.11 mm, 3–6
> segments, curl/bend/gravity, swept along/away from the guide/tangent + outward, lighter
> pigment/exposure, tapered tip; anchored at guide arc t≈0.3–0.98 and following the
> CURRENT solved guide point; no face/ear/neck/eye poking) added to the round-43
> root-anchored long wisps, round-42 60-strip thinner ribbons and the task-216/213
> stubble + scalp-shadow layers. It **adds `escape_diagnostics`** over 39 macro/back/detail
> frames (hair-mask coverage %, hair-mask luma/edge/HF/local contrast, whole-frame
> composite luma/edge/HF) on top of the existing **`wisp_diagnostics`, `strand_density`,
> `scalp_coverage` (12 ROIs) and `dark_stroke` non-regression**; the 8 reference boards
> and 6 sheets are kept. Round-43 v10 evidence is kept in `v10/`; `v10-v11-sheet.jpg` is
> a **JPEG-domain source-change before/after, not a post A/B** (same quality settings).
> Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v11 (round 44)

- **Escape-strand geometry layer (task-225, source-only)**: ~1,200–1,800 loose strands
  (15–45 mm; radius 0.04–0.11 mm; 3–6 segments; curl/bend/gravity; swept along/away from
  the guide/tangent + outward; lighter pigment/exposure; tapered tip) anchored at points
  along guide curves (t≈0.3–0.98; fringe/front, mid-length, ends) and following the
  current solved guide position at anchor t (so they follow pose/physics, not a rigid
  root); deterministic static seed; strict mask (no face/ear/neck/eye/nostril poking);
  bounded budget. **Outcome (measured below): escape-set hair-mask coverage 28.1034%→28.4419% (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF 1.036/1.035 —
  small, as expected for a bounded layer; loose individual strands are visible at
  ends/mid-length/back silhouette in the macro and back/detail close-ups (front/fringe
  escapes are subtle/hidden), but they remain sparse ribbon strips, NOT full fibres;
  strand detail still Partial; 0/8.** See `docs/hair-ribbons.md` Round-44 section for
  the exact source change and the generator's own measurements.
- **NEW `escape_diagnostics`** (v10→v11; 39 frames = 19 macro + 10 back + 10 detail):
  hair-mask coverage %, hair-mask mean luma / edge energy / HF energy / 8×8 local
  contrast (raw render, before from `v10/frame_stats.json` snapshot → after v11), and
  **composite** whole-frame `image_stats` on decoded JPEGs (after = shipped `frames/`
  for all 39; before = shipped `v10/<key>.jpg` for the 19 keys with kept v10 before-
  frames — 10 back + 5 macro-part + 2 crown + 2 hairline — and for the other 20 keys
  (5 macro-braid + 5 macro-end + 10 detail) a capture-time round-43 v10 worktree render
  at commit d389a8ddc, same q91/q83, decoded-JPEG numbers; `side_render_before_keys`;
  the JPEGs are not shipped — budget). 16 focus keys incl. braid-macro-braid/end,
  soft-waves back/detail, curly-macro-braid, chignon back/detail, high-ponytail back/detail.
- **Existing diagnostics re-baselined to v10**: `wisp_diagnostics` (6 hairline wisp-band
  proxy ROIs + `hairline_roi_cov`), `strand_density` (19 macro frames; before =
  `v10/frame_stats.json` snapshot), `scalp_coverage` (12 ROIs; before decoded v10 in
  `v10/`, after decoded v11 in `frames/`) and `dark_stroke` (v10→v11 non-regression; v10
  is the post-task-222 fixed baseline; v5 pre-fix 8,085 is history; longest-continuous-
  dark-run band metric).
- **v10 before-frames in `v10/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v10/frame_stats.json` (v10 hair-mask snapshot).
  `v10-v11-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v10→v11 primary-ROI dark<0.10 px
  935→935 (+0.0% vs v10; v10 is the
  post-task-222 fixed baseline, far below the v5 pre-fix 8,085). Longest continuous
  dark run 6→6 px — no new black band.
- **Hairline/parting/crown/wisp non-regression**: `scalp_coverage` 12 ROIs and
  `wisp_diagnostics` 6 ROIs are **essentially unchanged** — identical or within noise
  (crown −0.2% px, primary +0.0%, all-12 −0.2%; wisp-band proxy 13,013→13,013)
  because escape strands sit at lengths/ends/silhouette; no new stubble/shadow/60-strip
  change; no regression.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred
  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) and the
  hair-only `back`/`detail` views blur only the empty clear-colour gradient (no real
  backdrop); `macro-part`, `macro-crown`, `macro-hairline` and base head/backdrop views
  have a real backdrop. `macro-part` non-hair subject blur is 31–1,555 px (≤0.08% of
  frame; head/scalp essentially sharp; escape strands at mid/ends add foreground-depth
  pixels); `macro-crown` is head-included (far head rim/torso defocused);
  **`macro-hairline` is head-included front hairline/temple: real backdrop defocused,
  face/forehead in focus (37–222 px subject blur, ≤0.01% of frame)**.
- **History carried from corrected notes (rounds 37–43; unchanged)**: 6-sub-fibre braid
  **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px
  >8; still twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; long straight criss-cross strips remain essentially unchanged; displacement can
  reach ~1.38× amplitude); soft tip alpha **works** but recedes visible ends (coverage
  −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height);
  the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped
  v4→v5 frames do not show the claimed reduction and the dark core was **at least as dark/wide as v4**
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38) — superseded
  by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-213
  (round 37): 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter
  **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm
  radial) + 0.04–0.38 mm normal lift; crown/whorl **+2.8 smooth falloff 20–75 mm
  (≈0.84 at 55 mm)**; 2,157 scalp triangles / 0.03258 m². Task-216 cluster-bias/stubble
  fix (round 41), task-219 60 strips/guide thinner ribbons (round 42), task-222 long-wisp
  layer (round 43), task-225 mid-guide escape-strand layer (round 44).
- **No new post parameters, no new lights/material controls, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–43.

## Escape / silhouette diagnostics (v10 → v11; 39 macro/back/detail frames)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v10/frame_stats.json` snapshot, after from v11 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v10/<key>.jpg` for the 19 keys with kept v10 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-43 v10 worktree
render** (commit d389a8ddc, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v10→v11)**: v10→v11 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.10%→28.44% (+1.2% relative, +0.34 pp); hair-mask mean luma +0.4%, edge-energy ratio 1.005, HF ratio 1.005, 8x8 local-contrast ratio 1.002; composite (39 keys with before/after): mean luma +0.2%, edge ratio 1.036, HF ratio 1.035; by group: back (n=10) coverage 10.95%→11.08% (+1.2%), edge ratio 1.001, HF ratio 1.000; detail (n=10) coverage 21.53%→21.88% (+1.6%), edge ratio 1.008, HF ratio 1.006; macro (n=19) coverage 40.59%→41.03% (+1.1%), edge ratio 1.005, HF ratio 1.006. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1034%→28.4419%** (+1.2% relative, +0.34 pp); hair mean luma 0.2532→0.2543 (+0.4%); hair edge-energy ratio **1.005**, HF ratio **1.005**, 8×8 local-contrast ratio 1.002; composite (39 keys): mean luma 0.2160→0.2165 (+0.23%), edge ratio **1.036**, HF ratio **1.035**, local-contrast ratio 1.034.

By group:

| group | frames | hair coverage % v10→v11 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.59→41.0313 (+1.1%) | +0.5 | 1.005 | 1.006 | 1.003 | +0.26 | 1.035 | 1.036 |
| back | 10 | 10.9502→11.08 (+1.2%) | +0.2 | 1.001 | 1.000 | 1.000 | +0.10 | 1.030 | 1.027 |
| detail | 10 | 21.5319→21.884 (+1.6%) | +0.6 | 1.008 | 1.006 | 1.004 | +0.31 | 1.045 | 1.042 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v10→v11 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 15.9041→16.3518 (+0.45 pp) | +1.3 | 1.018 | 1.017 | 1.014 | +0.41 | 1.105 | 1.102 | v10 side render |
| braid-macro-end | macro | 8.0828→8.8671 (+0.78 pp) | +5.7 | 1.021 | 1.032 | 1.012 | +0.36 | 1.162 | 1.153 | v10 side render |
| soft-waves-macro-braid | macro | 48.3713→48.5311 (+0.16 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.09 | 1.010 | 1.010 | v10 side render |
| soft-waves-macro-end | macro | 33.1849→34.7504 (+1.57 pp) | +0.8 | 0.993 | 0.993 | 0.987 | +0.72 | 1.081 | 1.093 | v10 side render |
| curly-macro-braid | macro | 43.0969→43.4228 (+0.33 pp) | +0.3 | 1.000 | 1.000 | 1.000 | +0.24 | 1.024 | 1.023 | v10 side render |
| chignon-macro-braid | macro | 35.825→36.1717 (+0.35 pp) | +0.3 | 1.016 | 1.018 | 1.012 | +0.36 | 1.035 | 1.037 | v10 side render |
| chignon-macro-end | macro | 51.4531→52.3491 (+0.90 pp) | +1.4 | 1.048 | 1.052 | 1.040 | +1.43 | 1.096 | 1.099 | v10 side render |
| wolf-cut-macro-braid | macro | 38.5845→38.7496 (+0.17 pp) | +0.1 | 0.998 | 0.999 | 0.997 | +0.08 | 1.003 | 1.003 | v10 side render |
| soft-waves-back | back | 8.1419→8.2652 (+0.12 pp) | -0.2 | 1.001 | 1.001 | 1.000 | +0.05 | 1.032 | 1.032 | v10/ JPEG |
| soft-waves-detail | detail | 21.5428→21.7963 (+0.25 pp) | -0.1 | 1.001 | 1.000 | 1.004 | +0.15 | 1.037 | 1.038 | v10 side render |
| chignon-back | back | 30.5659→30.8456 (+0.28 pp) | +0.2 | 1.012 | 1.013 | 1.008 | +0.27 | 1.030 | 1.030 | v10/ JPEG |
| chignon-detail | detail | 39.6251→40.5205 (+0.90 pp) | +2.1 | 1.050 | 1.054 | 1.034 | +1.31 | 1.098 | 1.101 | v10 side render |
| high-ponytail-back | back | 3.7938→3.8058 (+0.01 pp) | -0.1 | 0.999 | 0.998 | 0.999 | +0.00 | 1.005 | 1.007 | v10/ JPEG |
| high-ponytail-detail | detail | 7.5286→7.5538 (+0.03 pp) | -0.0 | 1.000 | 1.000 | 1.001 | +0.05 | 1.009 | 1.008 | v10 side render |
| sleek-long-back | back | 10.3473→10.4191 (+0.07 pp) | +0.2 | 1.003 | 1.000 | 1.000 | +0.05 | 1.020 | 1.016 | v10/ JPEG |
| curly-back | back | 17.1172→17.2937 (+0.18 pp) | +0.2 | 1.000 | 1.000 | 1.001 | +0.15 | 1.031 | 1.031 | v10/ JPEG |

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
(identical/near-identical to v10; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v10 → v11; task-222 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v10 `v10/`, after =
decoded v11 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v10→v11)**: v10→v11 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 13013→13013 (0), wisp coverage 3.8066%→3.8066% (0.0 pp), components 686→686 (0), longest horizontal wisp run 57→57 px, dark<0.28 1.7572%→1.7572% (0.0 pp), bright-pink 96.1033%→96.1033% (0.0 pp), mean luma 0.6061→0.6061 (0.0); hairline macros: bright-pink mean 55.2%→55.2% (+0.0 pp), dark hair/stubble/wisp 23.1%→23.1% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

| wisp-band ROI | group | px | wisp<0.40 px v10→v11 | wisp % v10→v11 | components v10→v11 | longest run px | dark<0.28 % v10→v11 | bright-pink % v10→v11 | mean luma v10→v11 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→578 (+0) | 0.6713→0.6713 (+0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.115 | 99.3264→99.3264 | 0.6319→0.6319 |
| chignon-hairline-temple-right | temple | 25600 | 253→253 (+0) | 0.9883→0.9883 (+0.00 pp) | 54→54 (+0) | 6→6 | 0.0508→0.0508 | 99.0117→99.0117 | 0.5253→0.5253 |
| high-ponytail-hairline-temple-right | temple | 13750 | 14→14 (+0) | 0.1018→0.1018 (+0.00 pp) | 1→1 (+0) | 1→1 | 0.0→0.0 | 99.8982→99.8982 | 0.5092→0.5092 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 8339→8339 (+0) | 15.1618→15.1618 (+0.00 pp) | 303→303 (+0) | 57→57 | 7.3218→7.3218 | 84.5855→84.5855 | 0.568→0.568 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3633→3633 (+0) | 4.9095→4.9095 (+0.00 pp) | 315→315 (+0) | 16→16 | 2.5014→2.5014 | 94.8662→94.8662 | 0.6032→0.6032 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 13013→13013 (+0), coverage 3.8066%→3.8066% (+0.00 pp), components 686→686 (+0), dark<0.28 1.7572%→1.7572%, bright-pink 96.1033%→96.1033%, mean luma 0.6061→0.6061.
- **Forehead bands** (2 ROIs): wisp px 774→774 (+0), coverage 0.4461%→0.4461% (+0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0669%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391.
- **Temple bands** (2 ROIs): wisp px 267→267 (+0), coverage 0.6785%→0.6785% (+0.00 pp), components 55→55 (+0), dark<0.28 0.033%→0.033%, bright-pink 99.3215%→99.3215%, mean luma 0.5197→0.5197.
- **Hairline-crossing bands** (2 ROIs): wisp px 11972→11972 (+0), coverage 9.2806%→9.2806% (+0.00 pp), components 618→618 (+0), dark<0.28 4.5566%→4.5566%, bright-pink 90.4829%→90.4829%, mean luma 0.5882→0.5882.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v10→v11 | dark hair/stubble/wisp % v10→v11 | mean luma v10→v11 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 56.76→56.76 | 22.84→22.84 | 0.4614→0.4614 |
| high-ponytail-macro-hairline | hairline | 53.62→53.62 | 23.29→23.29 | 0.4447→0.4447 |
| chignon-macro-part | parting | 26.15→26.15 | 17.94→17.94 | 0.424→0.424 |
| braid-macro-part | parting | 30.37→30.37 | 11.85→11.85 | 0.4259→0.4259 |
| chignon-crown | crown-parting-view | 32.4→32.4 | 11.78→11.78 | 0.4442→0.4442 |
| sleek-long-macro-crown | crown | 0.86→0.85 | 22.01→21.99 | 0.3896→0.3896 |
| bubble-ponytail-macro-crown | crown | 2.7→2.71 | 52.2→52.15 | 0.3142→0.3142 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v10 → v11; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v10/frame_stats.json` snapshot, after = v11. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v10/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v10 before-frames.

**Measured verdict (v10→v11)**: v10→v11 over 19 macro frames: hair-mask coverage mean 40.59%→41.03% (+1.1% relative, +0.44 pp); hair-mask mean luma +0.5%, edge-energy ratio 1.005, HF ratio 1.006, 8x8 local-contrast ratio 1.003; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.0%, edge ratio 1.006, HF ratio 1.006. Per-view coverage: macro-braid 36.36%→36.65% (+0.8%); macro-crown 20.41%→20.50% (+0.5%); macro-end 37.39%→38.41% (+2.7%); macro-hairline 37.19%→37.24% (+0.1%); macro-part 57.46%→57.77% (+0.5%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v10→v11 | Δpp | hair mean luma v10→v11 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 15.9041→16.3518 | +0.448 | 0.2122→0.2149 | 1.018 | 1.017 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.3713→48.5311 | +0.160 | 0.2579→0.2579 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.0969→43.4228 | +0.326 | 0.2261→0.2267 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 35.825→36.1717 | +0.347 | 0.2949→0.2957 | 1.016 | 1.018 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.5845→38.7496 | +0.165 | 0.2987→0.299 | 0.998 | 0.999 | n/a | n/a | n/a |
| braid-macro-end | 8.0828→8.8671 | +0.784 | 0.2042→0.2159 | 1.021 | 1.032 | n/a | n/a | n/a |
| soft-waves-macro-end | 33.1849→34.7504 | +1.565 | 0.2407→0.2426 | 0.993 | 0.993 | n/a | n/a | n/a |
| curly-macro-end | 51.0844→52.246 | +1.162 | 0.2091→0.2109 | 1.001 | 1.002 | n/a | n/a | n/a |
| chignon-macro-end | 51.4531→52.3491 | +0.896 | 0.2475→0.2509 | 1.048 | 1.052 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.1229→43.8358 | +0.713 | 0.2734→0.2738 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-part | 49.2565→49.7985 | +0.542 | 0.2584→0.2588 | 0.997 | 0.998 | +0.08% | 1.007 | 1.006 |
| soft-waves-macro-part | 53.4999→53.8605 | +0.361 | 0.2775→0.2769 | 1.000 | 1.002 | +0.20% | 1.014 | 1.017 |
| curly-macro-part | 62.1032→62.3585 | +0.255 | 0.276→0.2759 | 1.001 | 1.001 | +0.15% | 1.011 | 1.011 |
| chignon-macro-part | 62.2949→62.5014 | +0.206 | 0.2567→0.2569 | 1.000 | 1.000 | +0.04% | 1.003 | 1.003 |
| wolf-cut-macro-part | 60.1432→60.3201 | +0.177 | 0.2987→0.2975 | 1.003 | 1.003 | -0.19% | 1.008 | 1.009 |
| sleek-long-macro-crown | 20.0502→20.1025 | +0.052 | 0.2483→0.2486 | 1.000 | 1.000 | +0.00% | 1.003 | 1.002 |
| bubble-ponytail-macro-crown | 20.7718→20.9068 | +0.135 | 0.3238→0.3238 | 0.998 | 0.999 | +0.00% | 1.002 | 1.002 |
| chignon-macro-hairline | 40.8062→40.8271 | +0.021 | 0.3285→0.3285 | 1.000 | 1.000 | +0.00% | 1.001 | 1.001 |
| high-ponytail-macro-hairline | 33.5745→33.6435 | +0.069 | 0.3024→0.3025 | 1.000 | 1.000 | +0.00% | 1.002 | 1.003 |

**Macro totals (19 frames)**: hair-mask coverage **40.59%→41.0313%** (+1.1% relative, +0.44 pp); hair-mask mean luma 0.265→0.2662 (+0.5%); hair edge-energy ratio **1.005**, HF ratio **1.006**, 8×8 local-contrast ratio 1.003. **Composite whole-frame** (9 keys): mean luma 0.2582→0.2583 (+0.03%), edge ratio 1.006, HF ratio 1.006.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v10 → v11)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v10 JPEG in `v10/`, after = decoded v11 JPEG in
`frames/` (both JPEG-decoded; same decoder; no mixed raw/JPEG). **Task-225 context**:
escape-strand geometry layer only (mid-guide anchored t≈0.3–0.98, 15–45 mm, radius
0.04–0.11 mm, lighter exposure; follows solved guide point); 60 strips, stubble, baby
hairs, long wisps and root-shadow unchanged — so pink/hairline/lower/parting/crown are a
non-regression check (hairline keys + chignon-crown allow ≤+2% non-material; secondary
≤+6%; others strict lower).

| key | group | ROI px | bright-pink px v10→v11 | bright-pink % v10→v11 | broad bright-skin % v10→v11 | mean luma v10→v11 | dark hair/stubble/wisp % v10→v11 | cover % v10→v11 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 801→800 | 0.86→0.85 | 10.97→10.99 | 0.3896→0.3896 | 22.01→21.99 | 99.14→99.15 | 0.1% |
| bubble-ponytail-macro-crown | crown | 90200 | 2438→2446 | 2.7→2.71 | 5.99→5.99 | 0.3142→0.3142 | 52.2→52.15 | 97.3→97.29 | -0.3% |
| chignon-macro-part | parting | 68400 | 17885→17885 | 26.15→26.15 | 21.68→21.68 | 0.424→0.424 | 17.94→17.94 | 73.85→73.85 | 0.0% |
| braid-macro-part | parting | 64600 | 19620→19620 | 30.37→30.37 | 12.49→12.49 | 0.4259→0.4259 | 11.85→11.85 | 69.63→69.63 | 0.0% |
| chignon-crown | crown-parting-view | 28600 | 9265→9265 | 32.4→32.4 | 25.47→25.47 | 0.4442→0.4442 | 11.78→11.78 | 67.6→67.6 | 0.0% |
| chignon-macro-hairline | hairline | 238000 | 135096→135096 | 56.76→56.76 | 42.76→42.76 | 0.4614→0.4614 | 22.84→22.84 | 43.24→43.24 | 0.0% |
| high-ponytail-macro-hairline | hairline | 289000 | 154951→154951 | 53.62→53.62 | 38.06→38.06 | 0.4447→0.4447 | 23.29→23.29 | 46.38→46.38 | 0.0% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8643→8643 | 30.01→30.01 | 16.94→16.94 | 0.4137→0.4137 | 19.68→19.68 | 69.99→69.99 | 0.0% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9728→9728 | 36.57→36.57 | 13.08→13.08 | 0.4315→0.4315 | 10.92→10.92 | 63.43→63.43 | 0.0% |
| soft-waves-macro-part | parting | 78376 | 7705→7473 | 9.83→9.53 | 1.32→1.3 | 0.2952→0.293 | 53.26→54.22 | 90.17→90.47 | 3.0% |
| wolf-cut-macro-part | parting | 78376 | 16760→16142 | 21.38→20.6 | 2.94→2.79 | 0.3389→0.3359 | 29.75→31.25 | 78.62→79.4 | 3.7% |
| curly-macro-part | parting | 78376 | 9211→9212 | 11.75→11.75 | 7.73→7.73 | 0.3259→0.3259 | 47.97→47.98 | 88.25→88.25 | -0.0% |

**Crown-macro (2 keys)**: bright-pink px 3239→3246 (-0.2% reduction); bright-pink 1.7622%→1.7661%; broad bright-skin 8.5294%→8.537% (-0.1%); mean luma 0.3519→0.3519 (+0.0%); dark hair/stubble/wisp 36.8237%→36.7954%; cover 98.2378%→98.2339%.

**Hairline macros (2 keys)**: bright-pink px 290047→290047 (+0.0% reduction); bright-pink 55.0374%→55.0374%; broad bright-skin 40.1841%→40.1829% (+0.0%); mean luma 0.453→0.453 (+0.0%); dark hair/stubble/wisp 23.0871%→23.0871%; cover 44.9626%→44.9626%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18371→18371 (+0.0% reduction); bright-pink 33.1606%→33.1606%; broad bright-skin 15.0884%→15.0884% (+0.0%); mean luma 0.4226→0.4226 (+0.0%); dark hair/stubble/wisp 15.4729%→15.4729%; cover 66.8394%→66.8394%.

**Primary (9 keys)**: bright-pink px 358427→358434 (-0.0% reduction); bright-pink 38.6319%→38.6327%; broad bright-skin 28.6688%→28.6696% (-0.0%); mean luma 0.4166→0.4166 (+0.0%); dark hair/stubble/wisp 23.8427%→23.8371%; cover 61.3681%→61.3673%.

**All 12 ROIs**: bright-pink px 392103→391261 (+0.2% reduction); bright-pink 33.7169%→33.6445%; broad bright-skin 23.6806%→23.67% (+0.0%); mean luma 0.3924→0.392 (+0.1%); dark hair/stubble/wisp 27.849%→28.0111%; cover 66.2831%→66.3555%.

**Measured verdict (v10→v11)**: crown-macro bright-pink px 3239->3246 (-0.2% vs v10; non-regression); hairline-macro bright-pink 290047->290047 (+0.0% vs v10; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 55.0%->55.0% of ROI, mean luma 0.4530->0.4530, dark hair/stubble 23.1%->23.1%); front-hairline/lower-part: chignon-lower 30.0%->30.0% (+0.0%), braid-lower 36.6%->36.6% (+0.0%); parting/crown-view: chignon-macro-part 26.1%->26.1% (+0.0%), braid-macro-part 30.4%->30.4% (+0.0%), chignon-crown 32.4%->32.4% (+0.0%); all 12 ROIs 392103->391261 (+0.2%)..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v10 → v11; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v10→v11
(before = v10 post-task-222 baseline; after = v11).

Primary ROI totals: <0.10 **935→935** (+0.0% vs v10), <0.12 1980→1980, <0.20 7965→7965, mean luma 0.4283→0.4283; longest continuous dark run 6→6 px.

| key | primary | <0.10 v10→v11 | <0.12 v10→v11 | <0.20 v10→v11 | mean luma v10→v11 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 775→775 | 1482→1482 | 4875→4875 | 0.424→0.424 | 6→6 |
| braid-macro-part | yes | 120→120 | 326→326 | 2087→2087 | 0.4259→0.4259 | 2→2 |
| chignon-crown | yes | 40→40 | 172→172 | 1003→1003 | 0.4442→0.4442 | 3→3 |
| soft-waves-macro-part | no | 34→37 | 162→178 | 11462→12150 | 0.2952→0.293 | 1→1 |
| wolf-cut-macro-part | no | 23→24 | 59→63 | 1436→1680 | 0.3389→0.3359 | 2→1 |
| curly-macro-part | no | 138→138 | 437→438 | 14736→14734 | 0.3259→0.3259 | 3→3 |

**Measured verdict (v10→v11)**: dark-stroke remains gone/stable after the task-225 escape-strand geometry layer change: v10->v11 primary-ROI dark<0.10 px 935->935 (+0.0% vs v10; v10 is already the post-task-222 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7965->7965; mean luma 0.4283->0.4283.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v11)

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

- `frames/<preset>-<view>.jpg` — **69 v11 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v11 pairs (back, closeup).
- `v10/<preset>-<view>.jpg` — 20 round-43 v10 flat frames (task-222 sources, q91) plus 8
  v10 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v10/frame_stats.json`** (v10 hair-mask counts/stats snapshot); `v10-v11-sheet.jpg`
  = round-43 v10 vs round-44 v11 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-43 v10 worktree render (same commit d389a8ddc, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v11 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v11 A/B, v10→v11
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

- **flat → v11** over the 20 flat pairs: mean hair-mask luma shift **+0.15%**,
  edge ratio **1.069**, HF ratio **1.066** (grain + bloom + tone;
  no sharpening or added structure).
- **v10 → v11** (round-43 v10 JPEG evidence on task-222 sources vs round-44 v11 on
  task-225 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.28%**, hair edge ratio **0.974**, HF ratio
  **0.985**, hair mean abs diff 3.15/255 (range
  2.25–4.31); background mean abs diff
  0.48/255, background edge ratio 2.036, HF ratio
  1.677. Deltas include the task-225
  escape-strand layer; not evidence that v11 post is better. Background caveat: the v10
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482437
  pixels/frame blurred on average; 557044 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 199893; macro-part
  non-hair subject blur range [31, 1555] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v11 frames (Rec.709, 0..1):

- mean luma 0.184–0.438 (aggregate 0.278)
- edge energy 0.0301–0.0738 (aggregate 0.0458)
- high-frequency energy 0.0214–0.0508 (aggregate 0.0319)
- 8x8 local contrast 0.0356–0.0733 (aggregate 0.0502)
- macro+crown+hairline frames (19): hair pixels mean 850825; mean luma 0.266; edge 0.0486; HF 0.0334
- crown macro (2): hair pixels mean 425185; mean luma 0.286; edge 0.0652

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
1x depth pass active): flat identical = **True**, v11 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-43 v10 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v10-extra python3 tools/render_hair_lookdev.py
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
- Round-44 lookdev was built on the FROZEN task-225 sources (see provenance for hashes:
  hair_scalp.rs fe077445… (escape-strand layer), hair_ribbons.rs b888cde4…,
  hair_generator_tests.rs 1e5b4b06…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md 361a3a65… — includes the round-36…44 addenda).
  The full 46-preset gallery rebuild is task-225's own evidence; this directory is the
  selected studio look-dev refresh. task-225 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.57 MiB** (41,491,068 bytes; budget
  37–40 MiB, task-226 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-43 `v10/` evidence is q91 base/q83 macro, so the
  v10→v11 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v10 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (31–1,555 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (37–222 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-210 (v10→v11
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
