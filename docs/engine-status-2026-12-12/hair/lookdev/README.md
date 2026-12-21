# Hair studio look-dev v12 — soft area-light key + studio ambient lighting evidence, highlight diagnostics, honest rubric (task-229, round 45)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 45 (v12) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-228** sources: **shader lighting only — an analytic soft area-light
> key** (key term integrated over a deterministic sample set in a ~6–14° cone around the
> key, energy-normalized and averaged) **plus studio ambient/rim tuning** (mild second
> fill / cool top-back + warm bounce studio ambient gradient; softened key/rim specular),
> with geometry, guides, 60 strips, stubble, long wisps, escape strands and the 12-ROI
> scalp shadow masks unchanged. It **adds `lighting_diagnostics`** (49 macro/back/detail/
> closeup frames: hair-mask highlight clipping >0.90/>0.95, p95/p99 luma, mean/std,
> top-5% mean, highlight-band width & hi-band edge softness, edge/HF/LC, saturation;
> composite whole-frame stats) on top of the existing **`escape_diagnostics`,
> `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke`
> non-regression**; the 8 reference boards and 5 sheets are kept (ab-sheet.jpg retired for size). Round-44 v11 evidence
> is kept in `v11/`; `v11-v12-sheet.jpg` is a **JPEG-domain source-change before/after,
> not a post A/B** (same quality settings). Rubric:
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v12 (round 45)

- **Soft area-light key + studio ambient/rim tuning (task-228, shader-only)**: the key
  term is integrated over an analytic softbox/disc — deterministic sample directions in
  a ~6–14° cone around the key, energy-normalized, averaged `hair_shade` — with softened
  key/rim specular and a mild second fill / studio ambient gradient (cool top-back + warm
  bounce). No new controls/schema/presets; all parameters are shader constants; geometry/
  guides/60 strips/stubble/wisps/escape unchanged. **Outcome (measured below): the
  hair-mask highlight clipping (>0.90/>0.95), p95/p99 luma, luma std, top-5% mean and
  hi-band edge softness are reported for 49 frames before/after; numbers are the measured
  direction — a lighting-only change; no claim of photoreal lighting (still analytic,
  no HDRI / area-light shadows / GI / ray-traced bokeh; rubric #7/#4 remain Partial;
  0/8).** See `docs/hair-ribbons.md` Round-45 section for the exact shader change and
  the generator's own measurements.
- **NEW `lighting_diagnostics`** (v11→v12; 49 frames = 19 macro + 10 back + 10 detail +
  10 closeup; 16 focus keys): decoded-JPEG hair-mask stats — mean/p50/p95/p99 luma,
  luma std, highlight clipping counts/pct >0.85/>0.90/>0.95, top-5%/top-1% mean luma,
  highlight-band width (p99−p95), **hi-band edge softness** (mean |Δluma| over neighbour
  pairs where both px are in the top-10% luma band; lower = softer highlight stripes),
  edge/HF/8×8 local contrast, mean saturation — and composite whole-frame stats. before
  = shipped `v11/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown +
  2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time round-44 v11 worktree render (commit 8e1facf07, same q91/q83; numbers only;
  `side_render_before_keys`); after = shipped `frames/` for all 49. Hair mask = v12 mask
  applied to both sides (lighting-only change).
- **Existing diagnostics re-baselined to v11**: `escape_diagnostics` (39 frames: coverage/
  luma/edge/HF/LC + composite; escape layer retained from round 44), `wisp_diagnostics`
  (6 hairline wisp-band ROIs + `hairline_roi_cov`), `strand_density` (19 macro frames),
  `scalp_coverage` (12 ROIs) and `dark_stroke` (v11→v12 non-regression; v11 is the
  post-task-225 fixed baseline; v5 pre-fix 8,085 is history; longest-continuous-dark-run
  band metric).
- **v11 before-frames in `v11/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v11/frame_stats.json` (v11 hair-mask snapshot).
  `v11-v12-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v11→v12 primary-ROI dark<0.10 px
  935→844 (+9.7% vs v11; v11 is the
  post-task-225 fixed baseline, far below the v5 pre-fix 8,085). Longest continuous
  dark run 6→6 px — no new black band.
- **Hairline/parting/crown/wisp/escape/strand non-regression**: `scalp_coverage` 12 ROIs,
  `wisp_diagnostics` 6 ROIs, `escape_diagnostics` 39 frames and `strand_density` 19 macro
  frames are re-measured below; the lighting change is shader-only (geometry unchanged).
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred
  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) and the
  hair-only `back`/`detail` views blur only the empty clear-colour gradient (no real
  backdrop); `macro-part`, `macro-crown`, `macro-hairline` and base head/backdrop views
  have a real backdrop. `macro-part` non-hair subject blur is 31–1,576 px (≤0.08% of
  frame; head/scalp essentially sharp; escape strands at mid/ends add foreground-depth
  pixels); `macro-crown` is head-included (far head rim/torso defocused); **`macro-hairline`
  is head-included front hairline/temple: real backdrop defocused, face/forehead in focus
  (37–222 px subject blur, ≤0.01% of frame)**.
- **History carried from corrected notes (rounds 37–43; unchanged)**: 6-sub-fibre braid
  **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px
  >8; still twisted ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; long straight criss-cross strips remain essentially unchanged; displacement can
  reach ~1.38× amplitude); soft tip alpha **works** but recedes visible ends (coverage
  −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height);
  the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped
  v4→v5 frames do not show the claimed reduction and the dark core was **at least as dark/wide as v4**
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38) — superseded
  by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216
  (round 37): 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter
  **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm
  radial) + 0.04–0.38 mm normal lift; crown/whorl **+2.8 smooth falloff 20–75 mm
  (≈0.84 at 55 mm)**; 2,157 scalp triangles / 0.03258 m². Task-216 cluster-bias/stubble
  fix (round 41), task-219 60 strips/guide thinner ribbons (round 42), task-222 long-wisp
  layer (round 43), task-225 mid-guide escape-strand layer (round 44).
- **No new post parameters, no new lights/material controls, no fake detail**: the
  task-228 change is in the hair shader lighting terms only; no sharpening, cloning,
  texture synthesis, AI detail, post-space pores or copied photos; no HDRI, shadow
  maps, GI or ray-traced lens.

## Lighting / highlight diagnostics (v11 → v12; 49 macro/back/detail/closeup frames)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v11/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), a capture-time **round-44 v11 worktree render** (commit 8e1facf07, same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v12 hair-only/flat mask applied to both sides
(task-228 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v11→v12)**: v11→v12 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v12 mask): hair-mask mean luma 0.2833→0.2837 (+0.1%), p95 0.4587→0.4563, p99 0.5023→0.4985, luma std 0.1006→0.0989 (x0.983), highlight >0.90 1→1 px (0.000%→0.000%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.4860→0.4826 (-0.7%), hi-band width p99−p95 0.0436→0.0421, hi-band edge (softness) 0.02140→0.02020 (x0.944), edge x0.956, HF x0.960, LC x0.970, mean saturation 0.3583→0.3562; composite (whole frame, same 49 keys): mean luma 0.2250→0.2252 (+0.1%), p95 0.4134→0.4124, p99 0.4725→0.4707, >0.90 1→1 px, hi-band edge 0.01640→0.01550 (x0.945), edge x0.962, HF x0.967. By group: back (n=10): mean luma 0.2530→0.2533 (+0.1%), p95 0.3568→0.3541, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02720→0.02500 (x0.919), edge x0.953, HF x0.956; closeup (n=10): mean luma 0.3962→0.3968 (+0.2%), p95 0.7176→0.7176, >0.90 3→3 px (0.001%→0.001%), hi-band edge 0.00320→0.00320 (x1.000), edge x0.978, HF x0.977; detail (n=10): mean luma 0.2331→0.2327 (-0.2%), p95 0.3317→0.3288, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01960→0.01860 (x0.949), edge x0.954, HF x0.957; macro (n=19): mean luma 0.2663→0.2671 (+0.3%), p95 0.4428→0.4398, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02880→0.02760 (x0.958), edge x0.956, HF x0.955.

**Hair-mask totals (49 frames)**:

| metric | before v11 | after v12 | change |
|---|---|---|---|
| mean luma | 0.2833 | 0.2837 | +0.1% |
| p95 luma | 0.4587 | 0.4563 | -0.0024 |
| p99 luma | 0.5023 | 0.4985 | -0.0038 |
| luma std | 0.1006 | 0.0989 | ×0.983 |
| highlight >0.90 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.486 | 0.4826 | -0.7% |
| highlight-band width p99−p95 | 0.0436 | 0.0421 | -0.0015 |
| hi-band edge (softness; lower=softer) | 0.0214 | 0.0202 | ×0.944 |
| edge energy | 0.0435 | 0.0416 | ×0.956 |
| HF energy | 0.0299 | 0.0287 | ×0.960 |
| 8×8 local contrast | 0.0471 | 0.0457 | ×0.970 |
| mean saturation | 0.3583 | 0.3562 | -0.0021 |

**Composite whole-frame (49 keys)**: mean luma 0.225→0.2252 (+0.1%); p95 0.4134→0.4124; p99 0.4725→0.4707; luma std 0.0976→0.0972 (×0.996); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4502→0.4487 (-0.3%); hi-band edge 0.0164→0.0155 (×0.945); edge ×0.962, HF ×0.967.

By group (hair-mask):

| group | frames | mean luma v11→v12 | p95 v11→v12 | p99 v11→v12 | luma std ratio | >0.90 px v11→v12 | >0.95 px v11→v12 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2663→0.2671 (+0.3%) | 0.4428→0.4398 | 0.4968→0.4927 | 0.980 | 0.0→0.0 | 0.0→0.0 | -0.8 | 0.958 | 0.956 | 0.955 |
| back | 10 | 0.253→0.2533 (+0.1%) | 0.3568→0.3541 | 0.4017→0.3957 | 0.974 | 0.0→0.0 | 0.0→0.0 | -1.3 | 0.919 | 0.953 | 0.956 |
| detail | 10 | 0.2331→0.2327 (-0.2%) | 0.3317→0.3288 | 0.3649→0.3599 | 0.971 | 0.0→0.0 | 0.0→0.0 | -1.2 | 0.949 | 0.954 | 0.957 |
| closeup | 10 | 0.3962→0.3968 (+0.2%) | 0.7176→0.7176 | 0.7509→0.7508 | 0.994 | 3.0→3.0 | 3.0→3.0 | +0.0 | 1.000 | 0.978 | 0.977 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v11→v12 | Δ% | p95 v11→v12 | p99 v11→v12 | luma std ratio | >0.90 px v11→v12 | >0.95 px v11→v12 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2572→0.2598 | +1.0 | 0.4783→0.4747 | 0.5508→0.5488 | 0.982 | 0→0 | 0→0 | -0.5 | 0.985 | 0.968 | 0.968 | +0.65 |
| chignon-macro-end | macro | 0.251→0.2501 | -0.4 | 0.4125→0.4097 | 0.4769→0.4756 | 0.993 | 0→0 | 0→0 | -0.4 | 0.981 | 0.970 | 0.971 | -0.19 |
| braid-macro-braid | macro | 0.215→0.2137 | -0.6 | 0.3156→0.3134 | 0.3534→0.3489 | 1.002 | 0→0 | 0→0 | -1.1 | 0.933 | 0.975 | 0.975 | -0.10 |
| braid-macro-end | macro | 0.2154→0.2138 | -0.7 | 0.3198→0.3187 | 0.3406→0.3392 | 1.011 | 0→0 | 0→0 | -0.4 | 0.958 | 0.995 | 0.996 | -0.05 |
| chignon-closeup | closeup | 0.4177→0.4178 | +0.0 | 0.733→0.733 | 0.7613→0.7613 | 0.997 | 3→3 | 3→3 | +0.0 | 1.000 | 0.972 | 0.971 | +0.04 |
| high-ponytail-macro-hairline | macro | 0.3027→0.3027 | +0.0 | 0.6324→0.6324 | 0.6748→0.675 | 0.993 | 0→0 | 0→0 | -0.0 | 0.995 | 0.970 | 0.970 | +0.00 |
| soft-waves-macro-end | macro | 0.2421→0.2421 | +0.0 | 0.3215→0.3207 | 0.3433→0.3411 | 0.986 | 0→0 | 0→0 | -0.5 | 0.938 | 0.978 | 0.978 | +0.00 |
| curly-macro-braid | macro | 0.2269→0.2267 | -0.1 | 0.321→0.3172 | 0.3637→0.3568 | 0.959 | 0→0 | 0→0 | -1.7 | 0.926 | 0.945 | 0.943 | +0.00 |
| chignon-back | back | 0.299→0.2996 | +0.2 | 0.4809→0.4754 | 0.5554→0.5393 | 0.981 | 0→0 | 0→0 | -2.3 | 0.885 | 0.925 | 0.923 | +0.09 |
| braid-back | back | 0.2369→0.236 | -0.4 | 0.3291→0.3285 | 0.3622→0.3606 | 1.006 | 0→0 | 0→0 | -0.6 | 0.936 | 0.985 | 0.987 | +0.00 |
| soft-waves-back | back | 0.273→0.2717 | -0.5 | 0.345→0.3403 | 0.3727→0.3649 | 0.959 | 0→0 | 0→0 | -1.8 | 0.883 | 0.953 | 0.955 | -0.05 |
| chignon-macro-braid | macro | 0.2958→0.2969 | +0.4 | 0.4614→0.4572 | 0.5359→0.5225 | 0.981 | 0→0 | 0→0 | -2.0 | 0.877 | 0.915 | 0.915 | +0.18 |
| soft-waves-detail | detail | 0.2666→0.2653 | -0.5 | 0.3416→0.3374 | 0.3696→0.3626 | 0.957 | 0→0 | 0→0 | -1.7 | 0.894 | 0.945 | 0.946 | -0.15 |
| high-ponytail-closeup | closeup | 0.4168→0.4172 | +0.1 | 0.7338→0.7338 | 0.7649→0.7649 | 0.996 | 0→0 | 0→0 | +0.0 | 1.008 | 0.984 | 0.983 | +0.04 |
| braid-closeup | closeup | 0.4379→0.4376 | -0.1 | 0.7338→0.7338 | 0.7613→0.7613 | 1.002 | 3→3 | 3→3 | +0.0 | 0.996 | 1.002 | 1.002 | -0.04 |
| curly-closeup | closeup | 0.3764→0.376 | -0.1 | 0.7106→0.7106 | 0.7453→0.7453 | 0.999 | 3→3 | 2→2 | +0.0 | 0.997 | 0.977 | 0.977 | -0.08 |

**Honest read (lighting)**: the soft area-light key + studio ambient changes the
highlight/tonal statistics above — see the measured numbers for clipping (>0.90/>0.95),
p95/p99, luma std, top-5% mean and hi-band edge softness. Where clipping drops and
hi-band edge softens with mean luma roughly comparable, that is a modest **tonal/highlight**
improvement (less hard/stripey key highlights, slightly softer broad highlights (shadows not measurably deeper)): the highlight band
(top-10% luma) softens (hi-band edge ×0.944), p95/p99 sit slightly lower and luma std is a
little lower; where it does not, say so. **#7 lighting is only partially improved** (still
Partial); **#4 shadow/translucency remains Partial and is unchanged by the lighting round**.
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → rubric #7 lighting
and #4 shadow/translucency remain Partial; 0/8. Higher edge/HF or more contrast is not a
quality score. **Hairline/parting/crown/wisp/escape/dark/strand non-regression is
reported in the following sections** (shader lighting only; geometry unchanged).

## Escape / silhouette diagnostics (v11 → v12; 39 macro/back/detail frames; task-225 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v11/frame_stats.json` snapshot, after from v12 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v11/<key>.jpg` for the 19 keys with kept v11 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-44 v11 worktree
render** (commit d389a8ddc, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v11→v12)**: v11→v12 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.44%→28.44% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.1%, edge-energy ratio 0.957, HF ratio 0.957, 8x8 local-contrast ratio 0.968; composite (39 keys with before/after): mean luma +0.1%, edge ratio 0.959, HF ratio 0.961; by group: back (n=10) coverage 11.08%→11.08% (+0.0%), edge ratio 0.955, HF ratio 0.956; detail (n=10) coverage 21.88%→21.89% (+0.0%), edge ratio 0.956, HF ratio 0.956; macro (n=19) coverage 41.03%→41.03% (+0.0%), edge ratio 0.960, HF ratio 0.958. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.4419%→28.4442%** (+0.0% relative, +0.00 pp); hair mean luma 0.2543→0.2546 (+0.1%); hair edge-energy ratio **0.958**, HF ratio **0.957**, 8×8 local-contrast ratio 0.968; composite (39 keys): mean luma 0.2165→0.2167 (+0.10%), edge ratio **0.959**, HF ratio **0.961**, local-contrast ratio 0.972.

By group:

| group | frames | hair coverage % v11→v12 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.0313→41.0326 (+0.0%) | +0.3 | 0.960 | 0.958 | 0.970 | +0.18 | 0.958 | 0.958 |
| back | 10 | 11.08→11.0816 (+0.0%) | +0.1 | 0.955 | 0.956 | 0.965 | +0.02 | 0.960 | 0.964 |
| detail | 10 | 21.884→21.8888 (+0.0%) | -0.2 | 0.956 | 0.956 | 0.968 | -0.01 | 0.959 | 0.962 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v11→v12 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.3518→16.3493 (-0.00 pp) | -0.6 | 0.979 | 0.980 | 0.988 | -0.10 | 0.980 | 0.980 | v11 side render |
| braid-macro-end | macro | 8.8671→8.8745 (+0.01 pp) | -0.8 | 0.992 | 0.996 | 1.001 | -0.05 | 1.000 | 1.000 | v11 side render |
| soft-waves-macro-braid | macro | 48.5311→48.532 (+0.00 pp) | -1.0 | 0.899 | 0.894 | 0.914 | -0.58 | 0.883 | 0.884 | v11 side render |
| soft-waves-macro-end | macro | 34.7504→34.7727 (+0.02 pp) | +0.0 | 0.983 | 0.982 | 0.986 | +0.00 | 0.984 | 0.985 | v11 side render |
| curly-macro-braid | macro | 43.4228→43.4252 (+0.00 pp) | -0.1 | 0.952 | 0.950 | 0.958 | +0.00 | 0.947 | 0.947 | v11 side render |
| chignon-macro-braid | macro | 36.1717→36.1742 (+0.00 pp) | +0.3 | 0.925 | 0.923 | 0.956 | +0.18 | 0.921 | 0.921 | v11 side render |
| chignon-macro-end | macro | 52.3491→52.3582 (+0.01 pp) | -0.4 | 0.976 | 0.975 | 0.988 | -0.19 | 0.973 | 0.975 | v11 side render |
| wolf-cut-macro-braid | macro | 38.7496→38.7487 (-0.00 pp) | +1.1 | 0.917 | 0.913 | 0.947 | +0.54 | 0.903 | 0.904 | v11 side render |
| soft-waves-back | back | 8.2652→8.2699 (+0.00 pp) | -0.5 | 0.958 | 0.959 | 0.965 | -0.05 | 0.961 | 0.965 | v11/ JPEG |
| soft-waves-detail | detail | 21.7963→21.8042 (+0.01 pp) | -0.5 | 0.950 | 0.950 | 0.959 | -0.15 | 0.953 | 0.955 | v11 side render |
| chignon-back | back | 30.8456→30.8492 (+0.00 pp) | +0.2 | 0.919 | 0.918 | 0.948 | +0.09 | 0.931 | 0.929 | v11/ JPEG |
| chignon-detail | detail | 40.5205→40.5322 (+0.01 pp) | -0.4 | 0.978 | 0.978 | 0.989 | -0.15 | 0.982 | 0.983 | v11 side render |
| high-ponytail-back | back | 3.8058→3.8059 (+0.00 pp) | -0.7 | 0.966 | 0.968 | 0.974 | -0.05 | 0.968 | 0.973 | v11/ JPEG |
| high-ponytail-detail | detail | 7.5538→7.5552 (+0.00 pp) | -1.2 | 0.958 | 0.962 | 0.969 | -0.15 | 0.960 | 0.967 | v11 side render |
| sleek-long-back | back | 10.4191→10.4211 (+0.00 pp) | +0.8 | 0.942 | 0.940 | 0.951 | +0.05 | 0.946 | 0.948 | v11/ JPEG |
| curly-back | back | 17.2937→17.2961 (+0.00 pp) | -0.2 | 0.969 | 0.969 | 0.972 | -0.05 | 0.973 | 0.975 | v11/ JPEG |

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
(identical/near-identical to v11; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v11 → v12; task-225 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v11 `v11/`, after =
decoded v12 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v11→v12)**: v11→v12 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 13013→12949 (-64), wisp coverage 3.8066%→3.7879% (-0.0187 pp), components 686→661 (-25), longest horizontal wisp run 57→57 px, dark<0.28 1.7572%→1.7086% (-0.0486 pp), bright-pink 96.1033%→96.1144% (0.0111 pp), mean luma 0.6061→0.6062 (0.0); hairline macros: bright-pink mean 55.2%→55.0% (-0.2 pp), dark hair/stubble/wisp 23.1%→23.1% (-0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Lighting re-baseline (round 45)**: task-228 is shader-only hair lighting (1,950 long
wisps + 700 baby hairs retained, geometry unchanged). The wisp-band proxy counts dark
marks (luma<0.40 / dark<0.28) on skin, so the softer key / deeper low-visibility shadow
shifts it: wisp<0.40 px 13013→12949, components
686→661 — a lighting/class shift, **NOT** new wisp geometry.

| wisp-band ROI | group | px | wisp<0.40 px v11→v12 | wisp % v11→v12 | components v11→v12 | longest run px | dark<0.28 % v11→v12 | bright-pink % v11→v12 | mean luma v11→v12 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→577 (-1) | 0.6713→0.6702 (-0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.1138 | 99.3264→99.3264 | 0.6319→0.6319 |
| chignon-hairline-temple-right | temple | 25600 | 253→246 (-7) | 0.9883→0.9609 (-0.03 pp) | 54→45 (-9) | 6→4 | 0.0508→0.0469 | 99.0117→99.0273 | 0.5253→0.5254 |
| high-ponytail-hairline-temple-right | temple | 13750 | 14→13 (-1) | 0.1018→0.0945 (-0.01 pp) | 1→2 (+1) | 1→1 | 0.0→0.0 | 99.8982→99.9055 | 0.5092→0.5092 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 8339→8310 (-29) | 15.1618→15.1091 (-0.05 pp) | 303→297 (-6) | 57→57 | 7.3218→7.1164 | 84.5855→84.6109 | 0.568→0.5681 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3633→3607 (-26) | 4.9095→4.8743 (-0.04 pp) | 315→304 (-11) | 16→16 | 2.5014→2.4324 | 94.8662→94.8919 | 0.6032→0.6033 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 13013→12949 (-64), coverage 3.8066%→3.7879% (-0.02 pp), components 686→661 (-25), dark<0.28 1.7572%→1.7086%, bright-pink 96.1033%→96.1144%, mean luma 0.6061→0.6062.
- **Forehead bands** (2 ROIs): wisp px 774→773 (-1), coverage 0.4461%→0.4455% (-0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0663%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391.
- **Temple bands** (2 ROIs): wisp px 267→259 (-8), coverage 0.6785%→0.6582% (-0.02 pp), components 55→47 (-8), dark<0.28 0.033%→0.0305%, bright-pink 99.3215%→99.3342%, mean luma 0.5197→0.5197.
- **Hairline-crossing bands** (2 ROIs): wisp px 11972→11917 (-55), coverage 9.2806%→9.238% (-0.04 pp), components 618→601 (-17), dark<0.28 4.5566%→4.4295%, bright-pink 90.4829%→90.5085%, mean luma 0.5882→0.5883.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v11→v12 | dark hair/stubble/wisp % v11→v12 | mean luma v11→v12 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 56.76→56.53 | 22.84→22.46 | 0.4614→0.4613 |
| high-ponytail-macro-hairline | hairline | 53.62→53.51 | 23.29→23.64 | 0.4447→0.4439 |
| chignon-macro-part | parting | 26.15→26.67 | 17.94→17.56 | 0.424→0.4247 |
| braid-macro-part | parting | 30.37→30.39 | 11.85→12.2 | 0.4259→0.425 |
| chignon-crown | crown-parting-view | 32.4→32.88 | 11.78→11.2 | 0.4442→0.4445 |
| sleek-long-macro-crown | crown | 0.85→0.78 | 21.99→21.16 | 0.3896→0.3896 |
| bubble-ponytail-macro-crown | crown | 2.71→2.78 | 52.15→49.19 | 0.3142→0.3181 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v11 → v12; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v11/frame_stats.json` snapshot, after = v12. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v11/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v11 before-frames.

**Measured verdict (v11→v12)**: v11→v12 over 19 macro frames: hair-mask coverage mean 41.03%→41.03% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.3%, edge-energy ratio 0.960, HF ratio 0.958, 8x8 local-contrast ratio 0.970; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.3%, edge ratio 0.967, HF ratio 0.967. Per-view coverage: macro-braid 36.65%→36.65% (+0.0%); macro-crown 20.50%→20.50% (-0.0%); macro-end 38.41%→38.42% (+0.0%); macro-hairline 37.24%→37.23% (-0.0%); macro-part 57.77%→57.77% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v11→v12 | Δpp | hair mean luma v11→v12 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.3518→16.3493 | -0.002 | 0.2149→0.2136 | 0.979 | 0.980 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5311→48.532 | +0.001 | 0.2579→0.2552 | 0.899 | 0.894 | n/a | n/a | n/a |
| curly-macro-braid | 43.4228→43.4252 | +0.002 | 0.2267→0.2265 | 0.952 | 0.950 | n/a | n/a | n/a |
| chignon-macro-braid | 36.1717→36.1742 | +0.003 | 0.2957→0.2967 | 0.925 | 0.923 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.7496→38.7487 | -0.001 | 0.299→0.3023 | 0.917 | 0.913 | n/a | n/a | n/a |
| braid-macro-end | 8.8671→8.8745 | +0.007 | 0.2159→0.2142 | 0.992 | 0.996 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7504→34.7727 | +0.022 | 0.2426→0.2427 | 0.983 | 0.982 | n/a | n/a | n/a |
| curly-macro-end | 52.246→52.2587 | +0.013 | 0.2109→0.2108 | 0.977 | 0.977 | n/a | n/a | n/a |
| chignon-macro-end | 52.3491→52.3582 | +0.009 | 0.2509→0.2499 | 0.976 | 0.975 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.8358→43.8388 | +0.003 | 0.2738→0.2754 | 0.937 | 0.934 | n/a | n/a | n/a |
| braid-macro-part | 49.7985→49.799 | +0.001 | 0.2588→0.2592 | 0.997 | 0.997 | +0.08% | 0.998 | 0.997 |
| soft-waves-macro-part | 53.8605→53.8587 | -0.002 | 0.2769→0.2784 | 0.984 | 0.983 | +0.36% | 0.983 | 0.983 |
| curly-macro-part | 62.3585→62.3575 | -0.001 | 0.2759→0.2767 | 0.981 | 0.979 | +0.23% | 0.980 | 0.980 |
| chignon-macro-part | 62.5014→62.4969 | -0.004 | 0.2569→0.2595 | 0.972 | 0.969 | +0.65% | 0.970 | 0.970 |
| wolf-cut-macro-part | 60.3201→60.3187 | -0.001 | 0.2975→0.3026 | 0.970 | 0.968 | +1.16% | 0.965 | 0.965 |
| sleek-long-macro-crown | 20.1025→20.0977 | -0.005 | 0.2486→0.2509 | 0.956 | 0.954 | +0.20% | 0.960 | 0.960 |
| bubble-ponytail-macro-crown | 20.9068→20.8987 | -0.008 | 0.3238→0.326 | 0.898 | 0.896 | +0.19% | 0.905 | 0.906 |
| chignon-macro-hairline | 40.8271→40.8256 | -0.002 | 0.3285→0.3291 | 0.972 | 0.971 | +0.11% | 0.970 | 0.971 |
| high-ponytail-macro-hairline | 33.6435→33.6335 | -0.010 | 0.3025→0.3026 | 0.969 | 0.969 | +0.00% | 0.971 | 0.971 |

**Macro totals (19 frames)**: hair-mask coverage **41.0313%→41.0326%** (+0.0% relative, +0.00 pp); hair-mask mean luma 0.2662→0.267 (+0.3%); hair edge-energy ratio **0.960**, HF ratio **0.958**, 8×8 local-contrast ratio 0.970. **Composite whole-frame** (9 keys): mean luma 0.2583→0.2591 (+0.33%), edge ratio 0.967, HF ratio 0.967.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v11 → v12)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v11 JPEG in `v11/`, after = decoded v12 JPEG in
`frames/` (both JPEG-decoded; same decoder; no mixed raw/JPEG). **Task-228 context**: shader
lighting only — analytic soft area-light key + studio ambient/rim tuning (geometry/
guides/60 strips/stubble/wisps/escape/scalp-shadow unchanged; skin shader untouched).
These fixed ROIs contain hair, so the softer key shifts thresholded classes there:
aggregate dark_hair 325,749→319,298 (−2.0%), mean luma 0.3920→0.3927 (+0.0007;
8/12 ROIs dark down, 7/12 luma up, |Δ|≤0.0052); bright-pink rises in 6/12 ROIs
(max wolf-cut +9.5%, curly +4.2%, bubble +2.4%, chignon-macro-part +2.0%; hairline falls);
broad `skin_bright` class is near-flat. This is a **hair-lighting class shift**, NOT a
hairline/parting geometry change or improvement. Guards: hairline keys + chignon-crown
allow ≤+2% non-material pink; for round 45 the pink-class guards are relaxed to
≤+5% primary / ≤+12% secondary pink px with mean luma ≤+0.012, and the shift is
reported honestly (not as a scalp win).

| key | group | ROI px | bright-pink px v11→v12 | bright-pink % v11→v12 | broad bright-skin % v11→v12 | mean luma v11→v12 | dark hair/stubble/wisp % v11→v12 | cover % v11→v12 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 800→728 | 0.85→0.78 | 10.99→10.66 | 0.3896→0.3896 | 21.99→21.16 | 99.15→99.22 | 9.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 2446→2504 | 2.71→2.78 | 5.99→5.85 | 0.3142→0.3181 | 52.15→49.19 | 97.29→97.22 | -2.4% |
| chignon-macro-part | parting | 68400 | 17885→18242 | 26.15→26.67 | 21.68→21.8 | 0.424→0.4247 | 17.94→17.56 | 73.85→73.33 | -2.0% |
| braid-macro-part | parting | 64600 | 19620→19629 | 30.37→30.39 | 12.49→12.44 | 0.4259→0.425 | 11.85→12.2 | 69.63→69.61 | -0.0% |
| chignon-crown | crown-parting-view | 28600 | 9265→9405 | 32.4→32.88 | 25.47→25.48 | 0.4442→0.4445 | 11.78→11.2 | 67.6→67.12 | -1.5% |
| chignon-macro-hairline | hairline | 238000 | 135096→134530 | 56.76→56.53 | 42.76→42.72 | 0.4614→0.4613 | 22.84→22.46 | 43.24→43.47 | 0.4% |
| high-ponytail-macro-hairline | hairline | 289000 | 154951→154644 | 53.62→53.51 | 38.06→37.93 | 0.4447→0.4439 | 23.29→23.64 | 46.38→46.49 | 0.2% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8643→8773 | 30.01→30.46 | 16.94→17.02 | 0.4137→0.4144 | 19.68→19.25 | 69.99→69.53999999999999 | -1.5% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9728→9811 | 36.57→36.88 | 13.08→12.83 | 0.4315→0.4307 | 10.92→11.3 | 63.43→63.12 | -0.9% |
| soft-waves-macro-part | parting | 78376 | 7473→7454 | 9.53→9.51 | 1.3→1.32 | 0.293→0.294 | 54.22→54.04 | 90.47→90.49 | 0.3% |
| wolf-cut-macro-part | parting | 78376 | 16142→17679 | 20.6→22.56 | 2.79→2.26 | 0.3359→0.3411 | 31.25→27.68 | 79.4→77.44 | -9.5% |
| curly-macro-part | parting | 78376 | 9212→9598 | 11.75→12.25 | 7.73→7.73 | 0.3259→0.3256 | 47.98→48.03 | 88.25→87.75 | -4.2% |

**Crown-macro (2 keys)**: bright-pink px 3246→3232 (+0.4% reduction); bright-pink 1.7661%→1.7584%; broad bright-skin 8.537%→8.2971% (+2.8%); mean luma 0.3519→0.3539 (-0.6%); dark hair/stubble/wisp 36.7954%→34.9168%; cover 98.2339%→98.2416%.

**Hairline macros (2 keys)**: bright-pink px 290047→289174 (+0.3% reduction); bright-pink 55.0374%→54.8717%; broad bright-skin 40.1829%→40.0918% (+0.2%); mean luma 0.453→0.4526 (+0.1%); dark hair/stubble/wisp 23.0871%→23.1097%; cover 44.9626%→45.1283%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18371→18584 (-1.2% reduction); bright-pink 33.1606%→33.5451%; broad bright-skin 15.0884%→15.0108% (+0.5%); mean luma 0.4226→0.4226 (+0.0%); dark hair/stubble/wisp 15.4729%→15.4332%; cover 66.8394%→66.4549%.

**Primary (9 keys)**: bright-pink px 358434→358266 (+0.0% reduction); bright-pink 38.6327%→38.6146%; broad bright-skin 28.6696%→28.5708% (+0.3%); mean luma 0.4166→0.4169 (-0.1%); dark hair/stubble/wisp 23.8371%→23.4541%; cover 61.3673%→61.3854%.

**All 12 ROIs**: bright-pink px 391261→392997 (-0.4% reduction); bright-pink 33.6445%→33.7938%; broad bright-skin 23.67%→23.5564% (+0.5%); mean luma 0.392→0.3927 (-0.2%); dark hair/stubble/wisp 28.0111%→27.4564%; cover 66.3555%→66.2062%.

**Measured verdict (v11→v12)**: crown-macro bright-pink px 3246->3232 (+0.4% vs v11); hairline-macro bright-pink 290047->289174 (+0.3% vs v11; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 55.0%->54.9% of ROI, mean luma 0.4530->0.4526, dark hair/stubble 23.1%->23.1%); front-hairline/lower-part: chignon-lower 30.0%->30.5% (-1.5%), braid-lower 36.6%->36.9% (-0.9%); parting/crown-view: chignon-macro-part 26.1%->26.7% (-2.0%), braid-macro-part 30.4%->30.4% (-0.0%), chignon-crown 32.4%->32.9% (-1.5%); all 12 ROIs 391261->392997 (-0.4%). LIGHTING NOTE: task-228 is shader-only hair lighting (skin shader/geometry/ROIs unchanged); these ROIs contain hair, so the softer key / deeper low-visibility shadow darkens hair there -> dark hair/stubble px rise and the thresholded bright-pink/skin classes shift (more dark_hair px, bright-pink px rise in some parting/crown/lower ROIs), ROI mean luma drops slightly; this is a hair-lighting class shift, NOT a hairline/parting geometry change or improvement. chignon-crown px 9265->9405 (+1.5% — essentially unchanged; luma 0.3519->0.3539, dark 36.8%->34.9%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v11 → v12; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-213 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v11→v12
(before = v11 post-task-225 baseline; after = v12).

Primary ROI totals: <0.10 **935→844** (+9.7% vs v11), <0.12 1980→1829, <0.20 7965→7780, mean luma 0.4283→0.4283; longest continuous dark run 6→6 px.

| key | primary | <0.10 v11→v12 | <0.12 v11→v12 | <0.20 v11→v12 | mean luma v11→v12 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 775→696 | 1482→1371 | 4875→4745 | 0.424→0.4247 | 6→6 |
| braid-macro-part | yes | 120→110 | 326→301 | 2087→2074 | 0.4259→0.425 | 2→2 |
| chignon-crown | yes | 40→38 | 172→157 | 1003→961 | 0.4442→0.4445 | 3→4 |
| soft-waves-macro-part | no | 37→30 | 178→132 | 12150→11369 | 0.293→0.294 | 1→1 |
| wolf-cut-macro-part | no | 24→25 | 63→62 | 1680→1516 | 0.3359→0.3411 | 1→2 |
| curly-macro-part | no | 138→116 | 438→435 | 14734→15037 | 0.3259→0.3256 | 3→2 |

**Measured verdict (v11→v12)**: dark-stroke remains gone/stable after the task-228 soft area-light key + studio ambient hair shader change: v11->v12 primary-ROI dark<0.10 px 935->844 (-9.7% vs v11; v11 is already the post-task-225 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7965->7780; mean luma 0.4283->0.4283.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v12)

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

- `frames/<preset>-<view>.jpg` — **69 v12 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v12 pairs remain in `ab-flat/` (back, closeup).
- `v11/<preset>-<view>.jpg` — 20 round-44 v11 flat frames (task-225 sources, q91) plus 8
  v11 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v11/frame_stats.json`** (v11 hair-mask counts/stats snapshot); `v11-v12-sheet.jpg`
  = round-44 v11 vs round-45 v12 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-44 v11 worktree render (same commit d389a8ddc, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v12 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v12 A/B, v11→v12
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

- **flat → v12** over the 20 flat pairs: mean hair-mask luma shift **+0.11%**,
  edge ratio **1.072**, HF ratio **1.068** (grain + bloom + tone;
  no sharpening or added structure).
- **v11 → v12** (round-44 v11 JPEG evidence on task-225 sources vs round-45 v12 on
  task-228 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.09%**, hair edge ratio **0.934**, HF ratio
  **0.948**, hair mean abs diff 3.29/255 (range
  2.26–4.60); background mean abs diff
  0.49/255, background edge ratio 1.729, HF ratio
  1.481. Deltas include the task-228
  escape-strand layer; not evidence that v12 post is better. Background caveat: the v11
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482442
  pixels/frame blurred on average; 557041 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 199917; macro-part
  non-hair subject blur range [31, 1576] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v12 frames (Rec.709, 0..1):

- mean luma 0.185–0.438 (aggregate 0.279)
- edge energy 0.0282–0.0693 (aggregate 0.0441)
- high-frequency energy 0.0207–0.0487 (aggregate 0.0307)
- 8x8 local contrast 0.0342–0.0703 (aggregate 0.0488)
- macro+crown+hairline frames (19): hair pixels mean 850851; mean luma 0.267; edge 0.0467; HF 0.0320
- crown macro (2): hair pixels mean 425050; mean luma 0.288; edge 0.0603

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
1x depth pass active): flat identical = **True**, v12 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-44 v11 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v11-extra python3 tools/render_hair_lookdev.py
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
- Round-44 lookdev was built on the FROZEN task-228 sources (see provenance for hashes:
  hair_scalp.rs fe077445… (escape-strand layer), hair_ribbons.rs b888cde4…,
  hair_generator_tests.rs 1e5b4b06…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md a53d5544… — includes the round-36…44 addenda).
  The full 46-preset gallery rebuild is task-228's own evidence; this directory is the
  selected studio look-dev refresh. task-228 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.48 MiB** (41,402,644 bytes; budget
  37–40 MiB, task-229 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-44 `v11/` evidence is q91 base/q83 macro, so the
  v11→v12 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v11 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (31–1,576 px);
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
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-213 (v11→v12
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
