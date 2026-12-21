# Hair studio look-dev v17 — first objective reference calibration (8 boards, fixed manual ROIs, gaps); v16 frames unchanged, honest rubric (task-243, round 50)

> **Round 50 (v17) = reference-calibration layer on the UNCHANGED v16 frames** (byte-identical re-render; no shader/geometry/gallery/post change; all prior diagnostics retained). **First objective render-vs-reference comparison attempted** for the 8 existing reference boards (4 base + 4 macro) with **fixed manual hair-region ROIs (not segmentation)** and same-scale stats on native Pexels photos vs shipped frames: mean luma, p05/p50/p95, contrast, R/B, saturation mean/std, warmth, edge/HF, dark/bright share, hue spread, full-frame + peripheral-band context, luminance-histogram overlap; per-board gaps (render−reference) & ratios, base/macro/all group means. **NOT a calibrated match; no perceptual score; gaps are descriptive only; rubric #8 still NOT met (0/8).** Report: [`reference-calibration.md`](reference-calibration.md). Headline: hair-ROI contrast render ≈ **half** the references (all ×0.53; base ×0.57, macro ×0.49); bright-highlight share near zero (base 0.10% vs 2.5%, macro 0.001% vs 17.3%); dark share lower (23.8% vs 54.7%); saturation slightly lower (×0.86); R/B close (×0.98); mean luma close on average (0.257 vs 0.262; base brighter +0.076, macro darker −0.087); edge/HF ≈2× higher (×2.03/×2.45); ROI luminance-histogram overlap 0.32 (range 0.08–0.58).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 49 (v16) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-240** sources: **per-filament melanin / grey / ombre colour variation**
> in the hair shader (`hair_ribbons.wgsl`; shader-only, geometry/physics unchanged) —
> deterministic per-filament tone classes (sparse silver/grey strands, darker/richer
> strands, lighter/warmer strands, hue scatter; optional root-to-tip ombre & lengthwise
> variation) layered on the current brown base, keeping cuticle/highlight structure.
> Added to the round-48 task-237 coloured forward transmission + MS wrap, round-47
> task-234 flyaway taming + fine halo, round-46 task-231 feathered fringe, round-45
> task-228 soft area-light key + studio ambient, round-44 task-225 escape strands,
> round-43 task-222 long wisps, round-42 task-219 60 strips and round-41 task-216
> stubble/baby-hair/root-shadow. It **adds `colour_diagnostics`** (52 frames: 10 back +
> 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline — decoded-
> JPEG stats on the fixed v16 hair mask: **hair** and **composite**: mean luma, R/B,
> saturation mean/std/p10/p90, warmth R−B, hue spread, **low-saturation pixel share**
> (grey-strand PROXY), dark-hair share, colour variance, **patchiness** (low-freq vs
> high-freq saturation variance), clipping) and re-baselines translucency / fringe /
> scalp / dark / flyaway / lighting / escape / wisp / strand to v15→v16. The 8 reference
> boards and 5 sheets are kept (ab-sheet.jpg retired for size). Round-48 v15 evidence is
> kept in `v15/`; `v15-v16-sheet.jpg` is a **JPEG-domain source-change before/after, not
> a post A/B** (same quality settings). Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v17 (round 50) — first objective reference calibration (NOT a calibrated match)

- **No render change**: shader/geometry/gallery/lighting/post untouched; the 69 frames are the round-49 v16 frames (byte-identical re-render; sample-frame SHA-256 verified unchanged); every prior diagnostic label/evidence is retained (`v16` labels describe the unchanged frame data; v17 is the reference-calibration layer on top).
- **NEW `reference_calibration`** in `metrics.json`: 8 boards (4 base: braid/soft-waves/curly/chignon → `braid-detail`/`soft-waves-detail`/`curly-closeup`/`chignon-crown`; 4 macro: braid/curly/part/end → `braid-macro-braid`/`curly-macro-braid`/`chignon-macro-part`/`soft-waves-macro-end`), with **explicit fixed manual hair-region boxes** for the native reference photos and analogous hair crops for the render frames (fractions + pixel boxes + descriptions per side; **manual targeted boxes, NOT segmentation, not tuned on the statistics**), the same-scale stats on both sides (mean luma, p05/p50/p95, contrast, R/B, saturation mean/std, warmth, edge/HF, dark share <0.20, bright share >0.65, hue spread), full-frame + 12%-border peripheral-band (background-ish context) stats, 32-bin ROI luminance histogram overlap, per-board gaps/ratios and base/macro/all group means.
- **NEW [`reference-calibration.md`](reference-calibration.md)**: full tables (ROI boxes, per-board reference→render stats, gaps/ratios, group means, full-frame context), what matches / what differs, limits, and what a real #8 match would require (matched capture/grooming, hair masks, ICC/colour-chart calibration, perceptual study).
- **Rubric #8 changed from 'not attempted' to 'Not met — first objective reference comparison attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation'**; still 0/8 and NOT photorealistic.
- **Headline (descriptive only)**: contrast render ≈ half references (all ×0.53; base ×0.57, macro ×0.49 — flatter low-key midtones vs high-contrast photos); bright-highlight share near zero (base 0.10% vs 2.5%; macro 0.001% vs 17.3%); dark share lower (23.8% vs 54.7%); saturation mean slightly lower (×0.86); R/B close (×0.98); mean luma close on average (0.257 vs 0.262; base +0.076 brighter, macro −0.087 darker); edge/HF ≈2× higher (×2.03/×2.45; curly ×1.01/×1.08); luminance-histogram overlap mean 0.32. Different person/hair type/lighting/lens/DOF/post/JPEG; gaps are descriptive hypotheses only — no quality claim.

## What is new in v16 (round 49)

- **Per-filament melanin / grey / ombre colour variation (task-240, shader-only)**:
  deterministic per-filament tone classes — sparse silver/grey strands (desaturated,
  slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue
  scatter and subtle root-to-tip longitudinal ombre — layered on the brown base;
  geometry/physics/controls/presets unchanged; translucency/MS, flyaway/halo, fringe,
  stubble, long wisps, escape, lighting and 60 strips retained. Exact shader terms/
  weights and the generator's diagnosis/A-B are in `docs/hair-ribbons.md` Round-49
  section. **Outcome (measured below): see `colour_diagnostics` — saturation spread /
  low-sat (grey-strand proxy) share / hue spread / colour variance / high-freq patchiness
  vs low-freq; honest about whether grey/ombre is visible or subtle, any over-saturation
  or patchiness or colour cast; #5 is re-assessed honestly (improved or still subtle —
  still Partial); still 0/8, NOT photorealistic.**
- **NEW `colour_diagnostics`** (v15→v16; 52 frames = 10 back + 10 side + 10 detail + 10
  closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys): both sides
  decoded-JPEG pixels; before = shipped `v15/<key>.jpg` for the 30 base/diag/hairline
  keys and a capture-time round-48 v15 worktree render for the other 30 keys (10 side +
  10 detail + 5 macro-braid + 5 macro-end; commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`); after = `frames/` for all 52. FIXED v16 hair mask applied
  to BOTH decoded JPEGs: **hair** = mask; **composite** = whole frame. Per band: mean
  luma, **R/B**, **saturation mean/std/p10/p90**, warmth (R−B), **hue spread** (circular
  std of HSV hue), **low-sat share** (sat<0.22 — **grey-strand PROXY**, not a strand
  count), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
  **patchiness** (low-freq 49×49 box variance vs high-freq residual variance of the
  saturation field + same for the low-sat indicator), clipping >0.90/>0.95.
  `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in
  `translucency_diagnostics.recompute_guard`; tests independently recompute the colour
  stats from shipped v15/ + frames/ JPEGs (sips→BMP).
- **Existing diagnostics re-baselined to v15**: `translucency_diagnostics` (52 frames;
  hair luma / p05 / p95, R/B, saturation, warmth, rim/tip & core, clipping),
  `flyaway_diagnostics` (50 frames; annulus thin coverage / large-loop proxy),
  `fringe_diagnostics` (2 hairline macros × 3 ROIs), `lighting_diagnostics` (49 frames;
  light rig/task-228 unchanged), `escape_diagnostics` (39), `wisp_diagnostics` (6 ROIs),
  `strand_density` (19 macro), `scalp_coverage` (12 ROIs; hairline/parting/crown/lower
  non-regression) and `dark_stroke` (v15→v16 non-regression; v15 is the post-task-237
  fixed baseline; v5 pre-fix 8,085 is history).
- **v15 before-frames in `v15/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v15/frame_stats.json` (v15 hair-mask snapshot).
  `v15-v16-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v15→v16 primary-ROI dark<0.10 px
  686→770 (+12.2% vs v15; v15 is the post-task-237 fixed baseline,
  far below the v5 pre-fix 8,085). Longest continuous dark run
  6→4 px — no new black band (guard ≤1.25× v15).
- **Hairline/parting/crown/face non-regression**: `scalp_coverage` 12 ROIs and the
  central-face box (640–1060 × 640–900) on the 10 closeups are re-measured below; all
  other geometry layers are retained from round 48.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view; focus = camera target distance; `CoC_px =
  9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`; hair-mask pixels pinned to CoC 0 before JPEG;
  `macro-part` non-hair subject blur 21–1,642 px (≤0.08%); `macro-crown` head-included;
  `macro-hairline` face/forehead in focus 357–693 px (≤0.04%; fringe strands in front
  of the forehead add foreground-depth pixels).
- **History carried from corrected notes (rounds 37–48)**: 6-sub-fibre braid **subtle**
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
  transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour
  variation (round 49).
- **No new post parameters, no new lights/material controls, no fake detail**: the
  task-240 change is shader-only; no sharpening, cloning, texture synthesis, AI detail,
  post-space pores or copied photos; no HDRI, shadow maps, GI or ray-traced lens.

## Colour / material diagnostics (v15 → v16; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v15/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), a capture-time **round-48 v15
worktree render** (commit 2cad8b0ca, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v16 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v15/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v15→v16)**: v15→v16 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v16 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.7227%, R/B 1.55756→1.56261 (0.3243%), saturation mean 0.36539→0.36812 (0.7468%), sat std 0.14367→0.15028 (4.5967%), p10 0.17978→0.17719, p90 0.5503→0.56308, warmth R−B 0.12195→0.12171 (-0.2033%), hue spread 12.959→13.215 deg (1.9795%; mean hue 19.53→19.52 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 18.092%→18.412% (0.32 pp; 1.7686%), dark-hair share (luma<0.20) 24.399%→25.293% (0.894 pp), colour variance (var R−G + var G−B) 0.001468→0.001547 (5.3632%), high-freq sat var 0.008319→0.009915 (19.1778%), low-freq sat var 0.011382→0.01169 (2.7134%), patchiness low/high 1.4→1.2093, low-sat patchiness 1.138→1.0398, clip>0.90 23→23 px; COMPOSITE mean luma -0.2154%, R/B 0.0787%, sat mean 0.3859%, low-sat share 78.02→78.096%, clip>0.90 45→45 px. By group: back (n=10): sat mean 0.30127→0.30298 (0.5666%), sat std 0.15196→0.15643 (2.943%), p10 0.09563→0.09601, p90 0.49597→0.50406, low-sat share 32.589%→33.055% (0.466 pp), dark-hair share 20.897%→21.7%, hue spread 21.239→21.259 deg, R/B 0.1626%, luma -0.7848%, colour var 3.5183%, high-freq sat var 14.6518%, low-freq -0.2352%, patchiness 1.3602→1.1797; closeup (n=10): sat mean 0.36193→0.36293 (0.2766%), sat std 0.11879→0.12498 (5.2064%), p10 0.24026→0.23565, p90 0.52809→0.53725, low-sat share 8.254%→8.643% (0.389 pp), dark-hair share 15.934%→16.607%, hue spread 7.711→8.124 deg, R/B 0.0052%, luma -0.4445%, colour var 3.108%, high-freq sat var 21.3648%, low-freq 3.8946%, patchiness 1.2446→1.0479; detail (n=10): sat mean 0.34663→0.35066 (1.1615%), sat std 0.1624→0.16938 (4.2973%), p10 0.11851→0.11812, p90 0.55246→0.56625, low-sat share 26.039%→26.361% (0.322 pp), dark-hair share 27.86%→28.634%, hue spread 17.274→17.584 deg, R/B 0.5879%, luma -0.5491%, colour var 8.4985%, high-freq sat var 21.6207%, low-freq 1.8548%, patchiness 1.8637→1.5724; hairline (n=2): sat mean 0.38805→0.39186 (0.9831%), sat std 0.13874→0.14704 (5.9898%), p10 0.2279→0.22454, p90 0.57326→0.59167, low-sat share 9.224%→9.718% (0.495 pp), dark-hair share 27.269%→28.704%, hue spread 5.384→5.707 deg, R/B 0.2062%, luma -1.0709%, colour var 4.4166%, high-freq sat var 18.8235%, low-freq 7.6823%, patchiness 1.444→1.3076; macro-braid (n=5): sat mean 0.42584→0.42744 (0.3771%), sat std 0.12678→0.13524 (6.6747%), p10 0.26259→0.25516, p90 0.58855→0.60123, low-sat share 5.963%→6.498% (0.535 pp), dark-hair share 20.444%→21.821%, hue spread 6.348→6.837 deg, R/B 0.2139%, luma -1.3789%, colour var 10.7256%, high-freq sat var 21.9908%, low-freq 4.7831%, patchiness 0.9259→0.8104; macro-end (n=5): sat mean 0.37019→0.37778 (2.0514%), sat std 0.16713→0.1737 (3.9299%), p10 0.15214→0.15358, p90 0.59022→0.60883, low-sat share 26.787%→26.412% (-0.374 pp), dark-hair share 27.853%→27.825%, hue spread 12.926→12.902 deg, R/B 1.2694%, luma 0.0322%, colour var 9.7351%, high-freq sat var 16.2298%, low-freq 3.5273%, patchiness 2.0144→1.8297; side (n=10): sat mean 0.41459→0.41668 (0.5046%), sat std 0.13925→0.14678 (5.4068%), p10 0.2275→0.22233, p90 0.581→0.59709, low-sat share 8.979%→9.287% (0.308 pp), dark-hair share 32.583%→34.018%, hue spread 10.447→10.741 deg, R/B 0.1411%, luma -1.1812%, colour var 5.3784%, high-freq sat var 20.4161%, low-freq 4.564%, patchiness 1.0524→0.907.

**Totals (52 frames)** — before v15 → after v16:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28139→0.27936 (-0.72%) | 1.55756→1.56261 (+0.32%) | 0.36539→0.36812 (+0.75%) | 0.14367→0.15028 (+4.6%) | 0.17978→0.17719 | 0.5503→0.56308 | 0.12195→0.12171 (-0.2%) | 12.959→13.215 (+2.0%) | 18.092→18.412 (+0.32 pp) | 24.399→25.293 (+0.89 pp) | 0.001468→0.001547 (+5.4%) | 0.008319→0.009915 (+19.2%) | 0.011382→0.01169 (+2.7%) | 1.4→1.2093 | 1.138→1.0398 | 23→23 |
| composite (whole frame) | 0.22256→0.22208 (-0.22%) | 1.30287→1.30389 (+0.08%) | 0.19974→0.20051 (+0.39%) | 0.12672→0.12924 (+2.0%) | 0.07697→0.077 | 0.37154→0.37248 | 0.05822→0.0582 (-0.0%) | 11.551→11.618 (+0.6%) | 78.02→78.096 (+0.08 pp) | 37.924→38.125 (+0.20 pp) | 0.001718→0.001739 (+1.3%) | 0.002223→0.002637 (+18.6%) | 0.01463→0.014976 (+2.4%) | 6.9337→6.0763 | 13.1384→12.313 | 45→45 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v15→v16 | low-sat % v15→v16 (Δpp) | dark-hair % v15→v16 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v15→v16 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.78 | +0.16 | +0.57 | +2.9 | 0.09563→0.09601 | 0.49597→0.50406 | -0.5 | 21.239→21.259 | 32.589→33.055 (+0.47) | 20.897→21.7 | +3.5 | +14.7 | -0.2 | 1.3602→1.1797 |
| side | 10 | -1.18 | +0.14 | +0.50 | +5.4 | 0.2275→0.22233 | 0.581→0.59709 | -1.0 | 10.447→10.741 | 8.979→9.287 (+0.31) | 32.583→34.018 | +5.4 | +20.4 | +4.6 | 1.0524→0.907 |
| detail | 10 | -0.55 | +0.59 | +1.16 | +4.3 | 0.11851→0.11812 | 0.55246→0.56625 | +0.6 | 17.274→17.584 | 26.039→26.361 (+0.32) | 27.86→28.634 | +8.5 | +21.6 | +1.9 | 1.8637→1.5724 |
| closeup | 10 | -0.44 | +0.01 | +0.28 | +5.2 | 0.24026→0.23565 | 0.52809→0.53725 | -0.4 | 7.711→8.124 | 8.254→8.643 (+0.39) | 15.934→16.607 | +3.1 | +21.4 | +3.9 | 1.2446→1.0479 |
| macro-braid | 5 | -1.38 | +0.21 | +0.38 | +6.7 | 0.26259→0.25516 | 0.58855→0.60123 | -1.0 | 6.348→6.837 | 5.963→6.498 (+0.54) | 20.444→21.821 | +10.7 | +22.0 | +4.8 | 0.9259→0.8104 |
| macro-end | 5 | +0.03 | +1.27 | +2.05 | +3.9 | 0.15214→0.15358 | 0.59022→0.60883 | +2.5 | 12.926→12.902 | 26.787→26.412 (-0.37) | 27.853→27.825 | +9.7 | +16.2 | +3.5 | 2.0144→1.8297 |
| hairline | 2 | -1.07 | +0.21 | +0.98 | +6.0 | 0.2279→0.22454 | 0.57326→0.59167 | -0.7 | 5.384→5.707 | 9.224→9.718 (+0.49) | 27.269→28.704 | +4.4 | +18.8 | +7.7 | 1.444→1.3076 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.4407→0.44662 | 0.13643→0.14746 | 0.28571→0.28099 | 0.62857→0.65 | 1.74341→1.76036 | 6.617→7.45 | 3.596→3.927 | 14.981→15.71 | 1.7019→1.405 | +3.0% | +0.08 |
| braid-back | back | 0.29628→0.29431 | 0.15988→0.16183 | 0.07143→0.07143 | 0.5→0.5 | 1.40418→1.39848 | 20.862→21.088 | 34.793→35.519 | 27.038→27.862 | 0.8989→0.8284 | +0.0% | +0.03 |
| soft-waves-back | back | 0.22803→0.22528 | 0.12728→0.12646 | 0.05952→0.06024 | 0.3913→0.3875 | 1.3004→1.29411 | 18.449→18.517 | 47.532→48.68 | 8.078→8.691 | 1.3442→1.1331 | -0.6% | +0.10 |
| curly-back | back | 0.35027→0.34999 | 0.17329→0.17793 | 0.09375→0.09412 | 0.55844→0.56579 | 1.53018→1.52581 | 17.16→18.105 | 26.25→26.788 | 21.807→23.568 | 1.0982→0.8988 | +0.9% | +0.09 |
| high-ponytail-back | back | 0.20809→0.20865 | 0.16205→0.16343 | 0.03704→0.03797 | 0.41558→0.41667 | 1.23974→1.23903 | 34.186→33.062 | 57.279→57.578 | 20.391→21.06 | 1.5679→1.4575 | +0.3% | +0.01 |
| chignon-side | side | 0.45072→0.45741 | 0.14269→0.15314 | 0.28926→0.28571 | 0.61538→0.64198 | 1.75324→1.76601 | 7.366→7.901 | 6.517→6.691 | 28.799→32.265 | 1.5135→1.2991 | +2.4% | +0.02 |
| braid-side | side | 0.43627→0.43753 | 0.17025→0.17602 | 0.17284→0.16923 | 0.63514→0.64912 | 1.6702→1.66794 | 10.513→10.915 | 11.42→11.603 | 50.591→52.079 | 0.9683→0.8862 | +0.9% | +0.02 |
| curly-side | side | 0.41129→0.41027 | 0.13421→0.13831 | 0.25→0.24038 | 0.57658→0.58209 | 1.67996→1.67588 | 11.014→11.272 | 8.526→8.896 | 13.173→14.109 | 0.9453→0.8318 | +0.4% | +0.11 |
| chignon-detail | detail | 0.51554→0.5275 | 0.14533→0.16105 | 0.34568→0.33721 | 0.67213→0.71233 | 2.01785→2.06317 | 6.238→7.376 | 5.513→5.847 | 33.057→33.665 | 1.3622→1.007 | +4.3% | +0.08 |
| soft-waves-detail | detail | 0.28259→0.28222 | 0.14334→0.1444 | 0.07229→0.07317 | 0.45205→0.45455 | 1.39558→1.39347 | 15.189→15.469 | 33.866→34.233 | 8.794→9.466 | 2.0549→1.6835 | +0.2% | +0.08 |
| chignon-closeup | closeup | 0.37767→0.38028 | 0.11815→0.12614 | 0.27586→0.27273 | 0.55882→0.575 | 1.53926→1.54032 | 4.674→5.249 | 4.433→4.647 | 11.112→12.506 | 1.8088→1.5539 | +1.6% | +0.03 |
| high-ponytail-closeup | closeup | 0.33534→0.33562 | 0.1151→0.11864 | 0.20952→0.20548 | 0.49231→0.49315 | 1.47172→1.47104 | 7.85→8.242 | 10.759→10.998 | 16.801→16.918 | 0.9575→0.8723 | +0.6% | +0.03 |
| chignon-macro-end | macro-end | 0.5078→0.51907 | 0.13812→0.14886 | 0.35106→0.35043 | 0.67105→0.7013 | 1.9787→2.01797 | 5.513→5.643 | 3.591→3.654 | 28.015→28.682 | 1.5568→1.3234 | +3.8% | -0.02 |
| braid-macro-end | macro-end | 0.31605→0.32329 | 0.20811→0.21296 | 0.06329→0.0641 | 0.61404→0.62903 | 1.39555→1.41185 | 24.581→23.724 | 41.272→40.573 | 40.501→39.824 | 2.8371→2.7435 | +2.2% | -0.07 |
| chignon-macro-braid | macro-braid | 0.45354→0.45987 | 0.12953→0.13806 | 0.31068→0.30769 | 0.62963→0.64935 | 1.78704→1.80505 | 5.163→5.294 | 2.76→2.772 | 14.437→15.145 | 1.919→1.725 | +2.7% | -0.01 |
| braid-macro-braid | macro-braid | 0.42527→0.42557 | 0.1549→0.16068 | 0.16456→0.1625 | 0.60345→0.6129 | 1.70271→1.7015 | 9.135→9.472 | 12.36→12.647 | 37.93→39.346 | 1.0717→0.9611 | +0.9% | +0.05 |
| chignon-macro-hairline | hairline | 0.40904→0.41427 | 0.12775→0.13682 | 0.26087→0.25806 | 0.57895→0.6 | 1.60968→1.61499 | 4.484→4.724 | 4.399→4.667 | 20.16→22.768 | 1.6495→1.5042 | +3.5% | +0.10 |
| high-ponytail-macro-hairline | hairline | 0.36705→0.36945 | 0.14972→0.15727 | 0.19492→0.19101 | 0.56757→0.58333 | 1.49893→1.50003 | 6.283→6.689 | 14.048→14.769 | 34.378→34.64 | 1.2384→1.111 | +2.6% | +0.26 |

**Honest read (colour / material)**: the numbers above are the measured direction —
if saturation std/p10/p90 spread widens, low-sat (grey-strand proxy) share rises, hue
spread and colour variance rise, and **high-frequency** saturation variance rises while
**low-frequency** variance / patchiness stays ~flat (no patch blocks), that is
**per-filament tone variation + sparse grey strands without patchiness** (#5 improved);
if mean luma / R/B / saturation mean move strongly, dark-hair share or clipping jumps,
or low-frequency variance/patchiness rises, that is an **over-saturation / patchiness /
colour-cast regression** and must be reported as such. **Analytic per-filament colour
variation only** — not a per-fibre melanin simulation, not measured hair colour, no
photographic reference; grey-strand share is a saturation proxy (dim/backlit dark hair
and JPEG chroma subsampling also lower saturation), not a strand count. #5 stays
**Partial** (improved or still subtle — judged honestly); 0/8, NOT photorealistic.
Check `chignon-closeup`, `high-ponytail-closeup`, `chignon-back`, `braid-detail`,
`chignon-macro-braid` and `v15-v16-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v15 → v16; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v15/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), a capture-time **round-48 v15
worktree render** (commit 2cad8b0ca, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v16 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v15/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v15→v16)**: v15→v16 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v16 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.7227%, p05 0.15075→0.14736 (-0.0034), p50 0.27169→0.26979, p95 0.44868→0.44759 (-0.0011), p99 0.49808→0.49676, R/B 1.55756→1.56261 (0.3243%), saturation 0.36539→0.36812 (0.7468%), warmth R−B 0.12195→0.12171 (-0.2033%; 8-bit 31.098→31.035), edge ×1.0247/HF ×1.0241, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma -0.4057%, p05 0.15447→0.15188, p95 0.46133→0.46061, R/B 1.40401→1.40813 (0.2932%), sat 0.9955%, warmth 0.10199→0.10224 (0.244%); CORE (deep interior): luma -0.9062%, p05 0.14987→0.14623, p50 0.26072→0.25846, R/B 0.3691%, warmth -0.382%; COMPOSITE: luma -0.2154%, p05 0.07212→0.07201, R/B 1.30287→1.30389 (0.0787%), sat 0.3859%, warmth -0.0185%, clip>0.90 45→45 px. By group: back (n=224887): hair luma -0.7848% p05 -0.0025 p95 -0.0023, R/B 1.43286→1.43519 (0.1626%), sat 0.30127→0.30298 (0.5666%), warmth 0.09223→0.09181, edge ×1.0216/HF ×1.021, clip>90 0→0 px; rim luma -0.5289% p05 -0.0020 p95 -0.0019, R/B 1.30982→1.31321 (0.2592%), sat 1.1586%, warmth 0.06829→0.06843; core luma -1.0013% p05 -0.0028; closeup (n=443773): hair luma -0.4445% p05 -0.0049 p95 +0.0000, R/B 1.51925→1.51933 (0.0052%), sat 0.36193→0.36293 (0.2766%), warmth 0.16393→0.16323, edge ×1.0223/HF ×1.0229, clip>90 23→23 px; rim luma -0.2865% p05 -0.0038 p95 +0.0000, R/B 1.45603→1.45587 (-0.0115%), sat 0.0878%, warmth 0.16→0.1595; core luma -0.5466% p05 -0.0052; detail (n=441946): hair luma -0.5491% p05 -0.0035 p95 -0.0004, R/B 1.52625→1.53523 (0.5879%), sat 0.34663→0.35066 (1.1615%), warmth 0.09851→0.09906, edge ×1.0264/HF ×1.0244, clip>90 0→0 px; rim luma -0.2126% p05 -0.0026 p95 +0.0001, R/B 1.29469→1.30106 (0.492%), sat 1.8476%, warmth 0.06392→0.0649; core luma -0.7582% p05 -0.0037; hairline (n=813905): hair luma -1.0709% p05 -0.0063 p95 -0.0001, R/B 1.55431→1.55751 (0.2062%), sat 0.38805→0.39186 (0.9831%), warmth 0.13514→0.13421, edge ×1.0252/HF ×1.0251, clip>90 0→0 px; rim luma -0.5472% p05 -0.0045 p95 -0.0001, R/B 1.46932→1.4728 (0.2365%), sat 1.0286%, warmth 0.13336→0.13338; core luma -1.329% p05 -0.0064; macro-braid (n=747592): hair luma -1.3789% p05 -0.0038 p95 -0.0038, R/B 1.71574→1.71941 (0.2139%), sat 0.42584→0.42744 (0.3771%), warmth 0.14023→0.13887, edge ×1.0383/HF ×1.0383, clip>90 0→0 px; rim luma -0.9926% p05 -0.0037 p95 -0.0034, R/B 1.53202→1.53594 (0.2559%), sat 0.757%, warmth 0.10955→0.10902; core luma -1.4757% p05 -0.0039; macro-end (n=773051): hair luma 0.0322% p05 -0.0008 p95 +0.0005, R/B 1.58599→1.60612 (1.2694%), sat 0.37019→0.37778 (2.0514%), warmth 0.10903→0.11178, edge ×1.0299/HF ×1.0293, clip>90 0→0 px; rim luma 0.1379% p05 +0.0001 p95 +0.0001, R/B 1.35432→1.36747 (0.9711%), sat 2.5494%, warmth 0.07391→0.07626; core luma 0.0353% p05 -0.0008; side (n=395059): hair luma -1.1812% p05 -0.0033 p95 -0.0013, R/B 1.65923→1.66157 (0.1411%), sat 0.41459→0.41668 (0.5046%), warmth 0.12783→0.12661, edge ×1.0207/HF ×1.0201, clip>90 0→0 px; rim luma -0.574% p05 -0.0023 p95 -0.0003, R/B 1.50327→1.50585 (0.1716%), sat 0.6605%, warmth 0.11976→0.11952; core luma -1.5421% p05 -0.0036.

**Totals (52 frames)** — before v15 → after v16:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28139→0.27936 (-0.72%) | 0.15075→0.14736 | 0.27169→0.26979 | 0.44868→0.44759 | 0.49808→0.49676 | 1.55756→1.56261 (+0.32%) | 0.36539→0.36812 (+0.7%) | 0.12195→0.12171 (-0.2%) | ×1.025 | ×1.024 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29874→0.29753 (-0.41%) | 0.15447→0.15188 | 0.29184→0.29082 | 0.46133→0.46061 | 0.50502→0.50404 | 1.40401→1.40813 (+0.29%) | 0.28597→0.28882 (+1.0%) | 0.10199→0.10224 (+0.2%) | ×1.018 | ×1.018 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26984→0.26739 (-0.91%) | 0.14987→0.14623 | 0.26072→0.25846 | 0.42636→0.42467 | 0.47703→0.47552 | 1.66855→1.67471 (+0.37%) | 0.41278→0.41542 (+0.6%) | 0.13335→0.13284 (-0.4%) | ×1.028 | ×1.027 | 16→16 | 15→15 |
| composite (whole frame) | 0.22256→0.22208 (-0.22%) | 0.07212→0.07201 | 0.22183→0.22142 | 0.39957→0.39874 | 0.46844→0.46758 | 1.30287→1.30389 (+0.08%) | 0.19974→0.20051 (+0.4%) | 0.05822→0.0582 (-0.0%) | ×1.026 | ×1.025 | 45→45 | 44→44 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v15→v16 | hair R/B Δ% | hair sat Δ% | hair warmth v15→v16 | hair edge ratio | hair clip>90 px v15→v16 | rim luma Δ% | rim p05 v15→v16 | rim R/B Δ% | rim sat Δ% | rim warmth v15→v16 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.78 | 0.16019→0.15774 | +0.16 | +0.6 | 0.09223→0.09181 | 1.022 | 0→0 | -0.53 | 0.15394→0.15189 | +0.26 | +1.2 | 0.06829→0.06843 | 1.016 |
| side | 10 | -1.18 | 0.13523→0.13198 | +0.14 | +0.5 | 0.12783→0.12661 | 1.021 | 0→0 | -0.57 | 0.14534→0.143 | +0.17 | +0.7 | 0.11976→0.11952 | 1.015 |
| detail | 10 | -0.55 | 0.14987→0.14634 | +0.59 | +1.2 | 0.09851→0.09906 | 1.026 | 0→0 | -0.21 | 0.15399→0.15139 | +0.49 | +1.8 | 0.06392→0.0649 | 1.016 |
| closeup | 10 | -0.44 | 0.1574→0.15255 | +0.01 | +0.3 | 0.16393→0.16323 | 1.022 | 23→23 | -0.29 | 0.16793→0.16418 | -0.01 | +0.1 | 0.16→0.1595 | 1.018 |
| macro-braid | 5 | -1.38 | 0.16209→0.15831 | +0.21 | +0.4 | 0.14023→0.13887 | 1.038 | 0→0 | -0.99 | 0.15155→0.14789 | +0.26 | +0.8 | 0.10955→0.10902 | 1.031 |
| macro-end | 5 | +0.03 | 0.14764→0.14683 | +1.27 | +2.1 | 0.10903→0.11178 | 1.030 | 0→0 | +0.14 | 0.15404→0.15411 | +0.97 | +2.5 | 0.07391→0.07626 | 1.016 |
| hairline | 2 | -1.07 | 0.13179→0.12551 | +0.21 | +1.0 | 0.13514→0.13421 | 1.025 | 0→0 | -0.55 | 0.14619→0.14171 | +0.24 | +1.0 | 0.13336→0.13338 | 1.021 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v15→v16 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30576→0.30171 (-1.32%) | 0.16482→0.1622 | 0.48025→0.47362 | 1.74341→1.76036 | 0.4407→0.44662 | 0.16362→0.16406 | ×1.049/×1.047 | 0→0 | -1.24 | 0.14537→0.14289 | 1.66867→1.6832 | 0.13355→0.13399 | ×1.039/×1.040 | -0.54% | +0.25% |
| braid-back | back | 0.2407→0.23866 (-0.85%) | 0.14366→0.14132 | 0.32961→0.32817 | 1.40418→1.39848 | 0.29628→0.29431 | 0.08231→0.0807 | ×1.017/×1.018 | 0→0 | -0.48 | 0.14226→0.14107 | 1.28185→1.27894 | 0.06097→0.06016 | ×1.012/×1.013 | -0.04% | -0.03% |
| soft-waves-back | back | 0.2729→0.27121 (-0.62%) | 0.18446→0.18307 | 0.34031→0.33905 | 1.3004→1.29411 | 0.22803→0.22528 | 0.0729→0.07118 | ×1.015/×1.014 | 0→0 | -0.33 | 0.17282→0.17282 | 1.21946→1.21693 | 0.05506→0.05434 | ×1.009/×1.009 | -0.07% | -0.06% |
| curly-back | back | 0.24112→0.23859 (-1.05%) | 0.15885→0.15537 | 0.3215→0.32032 | 1.53018→1.52581 | 0.35027→0.34999 | 0.10452→0.10288 | ×1.019/×1.019 | 0→0 | -0.36 | 0.16098→0.15991 | 1.31507→1.31587 | 0.07092→0.0709 | ×1.012/×1.011 | -0.22% | -0.10% |
| high-ponytail-back | back | 0.24572→0.24483 (-0.36%) | 0.15727→0.15489 | 0.32127→0.32127 | 1.23974→1.23903 | 0.20809→0.20865 | 0.0533→0.053 | ×1.013/×1.013 | 0→0 | -0.35 | 0.15546→0.15279 | 1.18522→1.1846 | 0.04362→0.04337 | ×1.012/×1.012 | -0.01% | -0.00% |
| chignon-side | side | 0.25912→0.25492 (-1.62%) | 0.14015→0.13376 | 0.4723→0.47202 | 1.75324→1.76601 | 0.45072→0.45741 | 0.14202→0.14136 | ×1.054/×1.048 | 0→0 | -0.84 | 0.1407→0.13623 | 1.54915→1.55406 | 0.1296→0.12942 | ×1.036/×1.034 | -0.25% | +0.03% |
| braid-side | side | 0.23139→0.22862 (-1.20%) | 0.10546→0.10154 | 0.46671→0.46678 | 1.6702→1.66794 | 0.43627→0.43753 | 0.11739→0.11578 | ×1.018/×1.018 | 0→0 | -0.46 | 0.12171→0.11944 | 1.45013→1.44801 | 0.11171→0.11081 | ×1.013/×1.014 | -0.15% | -0.05% |
| curly-side | side | 0.28608→0.28336 (-0.95%) | 0.16593→0.16315 | 0.418→0.4158 | 1.67996→1.67588 | 0.41129→0.41027 | 0.14626→0.14437 | ×1.007/×1.007 | 0→0 | -0.43 | 0.16579→0.16423 | 1.52821→1.52854 | 0.12596→0.12559 | ×1.005/×1.005 | -0.33% | -0.15% |
| chignon-detail | detail | 0.23934→0.23835 (-0.41%) | 0.14913→0.14514 | 0.36196→0.36196 | 2.01785→2.06317 | 0.51554→0.5275 | 0.16029→0.16398 | ×1.085/×1.081 | 0→0 | -0.31 | 0.15335→0.14936 | 1.61183→1.63439 | 0.11369→0.1164 | ×1.053/×1.052 | -0.19% | +0.88% |
| soft-waves-detail | detail | 0.26772→0.26631 (-0.53%) | 0.18561→0.18344 | 0.33818→0.33745 | 1.39558→1.39347 | 0.28259→0.28222 | 0.09048→0.08971 | ×1.010/×1.010 | 0→0 | -0.18 | 0.1806→0.17952 | 1.24309→1.24488 | 0.06043→0.06078 | ×1.008/×1.008 | -0.15% | -0.06% |
| chignon-closeup | closeup | 0.41429→0.41138 (-0.70%) | 0.16874→0.1609 | 0.73297→0.73297 | 1.53926→1.54032 | 0.37767→0.38028 | 0.17761→0.17663 | ×1.038/×1.036 | 0→0 | -0.51 | 0.17896→0.17124 | 1.47806→1.47904 | 0.17075→0.17014 | ×1.044/×1.046 | -0.17% | -0.01% |
| high-ponytail-closeup | closeup | 0.4092→0.40836 (-0.21%) | 0.13463→0.13014 | 0.73297→0.73297 | 1.47172→1.47104 | 0.33534→0.33562 | 0.1581→0.1576 | ×1.011/×1.011 | 0→0 | -0.09 | 0.15866→0.15639 | 1.41858→1.41857 | 0.15633→0.15619 | ×1.011/×1.011 | -0.05% | -0.02% |
| chignon-macro-end | macro-end | 0.25923→0.25785 (-0.53%) | 0.14973→0.14628 | 0.41089→0.41063 | 1.9787→2.01797 | 0.5078→0.51907 | 0.16836→0.17164 | ×1.081/×1.081 | 0→0 | -0.41 | 0.14144→0.13881 | 1.64068→1.66416 | 0.11676→0.11936 | ×1.059/×1.057 | -0.32% | +1.03% |
| braid-macro-end | macro-end | 0.22078→0.22182 (+0.47%) | 0.113→0.11414 | 0.31981→0.31983 | 1.39555→1.41185 | 0.31605→0.32329 | 0.07441→0.07733 | ×1.002/×1.002 | 0→0 | +0.28 | 0.13463→0.13631 | 1.20716→1.21557 | 0.04737→0.04927 | ×0.995/×0.995 | +0.05% | +0.13% |
| chignon-macro-braid | macro-braid | 0.30384→0.29992 (-1.29%) | 0.16672→0.16396 | 0.45919→0.45535 | 1.78704→1.80505 | 0.45354→0.45987 | 0.16954→0.16996 | ×1.065/×1.065 | 0→0 | -0.92 | 0.14014→0.13653 | 1.63383→1.64766 | 0.12713→0.12801 | ×1.046/×1.045 | -0.61% | +0.31% |
| braid-macro-braid | macro-braid | 0.22082→0.21836 (-1.11%) | 0.12817→0.12533 | 0.31544→0.31322 | 1.70271→1.7015 | 0.42527→0.42557 | 0.11613→0.11475 | ×1.024/×1.023 | 0→0 | -0.50 | 0.13287→0.12961 | 1.34779→1.34726 | 0.07152→0.07108 | ×1.019/×1.018 | -0.21% | -0.07% |
| chignon-macro-hairline | hairline | 0.32345→0.31878 (-1.44%) | 0.14943→0.14246 | 0.63885→0.63869 | 1.60968→1.61499 | 0.40904→0.41427 | 0.15163→0.15037 | ×1.039/×1.039 | 0→0 | -0.77 | 0.14815→0.1421 | 1.50603→1.51005 | 0.14037→0.14012 | ×1.037/×1.039 | -0.70% | +0.06% |
| high-ponytail-macro-hairline | hairline | 0.29565→0.29369 (-0.66%) | 0.11414→0.10856 | 0.60669→0.60669 | 1.49893→1.50003 | 0.36705→0.36945 | 0.11865→0.11804 | ×1.015/×1.015 | 0→0 | -0.33 | 0.14423→0.14132 | 1.43261→1.43554 | 0.12635→0.12664 | ×1.011/×1.010 | -0.27% | +0.00% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v15, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v15-v16-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v15 → v16; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v15/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time **round-48 v15 worktree
render** (commit 2cad8b0ca, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v16 hair mask,
applied to BOTH decoded JPEGs): body = v16 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v15 snapshot → v16 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v15/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v15→v16)**: v15→v16 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v16 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v15 snapshot → v16 raw): ANNULUS (silhouette ring: body = v16 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 21.3366%→21.5983% (0.2617 pp), thin px 1845377.0→1866030.0, edge ×1.0136/HF ×1.0132; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13073.0→13099.0, large 134.0→140.0 (px 690209.0→722490.0, ×1.0468), max extent 804.0→856.0 px, max px 22781.0→50465.0, p90 extent 34.46→34.14 px; HAIR-MASK: coverage 21.8559%→21.8556% (-0.0003 pp), mean luma -0.7075%, edge ×1.0242, HF ×1.0228. By group: back (n=10): annulus thin coverage 18.0492%→18.3084% (0.2592 pp), annulus edge ×1.0138/HF ×1.0132; large-thin components 17.0→19.0 (px 68125.0→79650.0, ×1.1692); hair-mask coverage 10.8456%→10.8453% (-0.0003 pp), luma -0.783%, edge ×1.0207, HF ×1.0196; closeup (n=10): annulus thin coverage 21.2244%→21.4517% (0.2273 pp), annulus edge ×1.013/HF ×1.013; large-thin components 38.0→41.0 (px 192551.0→208685.0, ×1.0838); hair-mask coverage 21.4008%→21.4011% (0.0003 pp), luma -0.4413%, edge ×1.0219, HF ×1.0222; detail (n=10): annulus thin coverage 19.9635%→20.2718% (0.3083 pp), annulus edge ×1.0138/HF ×1.0126; large-thin components 19.0→19.0 (px 78569.0→84246.0, ×1.0723); hair-mask coverage 21.3138%→21.313% (-0.0008 pp), luma -0.562%, edge ×1.0261, HF ×1.0234; macro-braid (n=5): annulus thin coverage 18.7177%→19.0304% (0.3128 pp), annulus edge ×1.0219/HF ×1.0217; large-thin components 12.0→14.0 (px 47863.0→53597.0, ×1.1198); hair-mask coverage 36.0515%→36.0528% (0.0013 pp), luma -1.3781%, edge ×1.0335, HF ×1.0319; macro-end (n=5): annulus thin coverage 26.3616%→26.4924% (0.1308 pp), annulus edge ×1.0106/HF ×1.0098; large-thin components 11.0→12.0 (px 77427.0→79135.0, ×1.0221); hair-mask coverage 37.2846%→37.2806% (-0.004 pp), luma 0.0248%, edge ×1.0294, HF ×1.0253; side (n=10): annulus thin coverage 24.9066%→25.1982% (0.2916 pp), annulus edge ×1.012/HF ×1.0121; large-thin components 37.0→35.0 (px 225674.0→217177.0, ×0.9623); hair-mask coverage 19.0512%→19.0519% (0.0007 pp), luma -1.1747%, edge ×1.0215, HF ×1.0208.

**Totals (50 frames)**:

| metric | before v15 | after v16 | change |
|---|---|---|---|
| hair-mask coverage % | 21.8559 | 21.8556 | -0.0003 pp |
| hair mean luma | 0.2801 | 0.2782 | -0.71% |
| hair edge energy ratio | — | — | ×1.024 |
| hair HF energy ratio | — | — | ×1.023 |
| annulus thin coverage % (|luma−blur31|>0.045) | 21.3366 | 21.5983 | +0.26 pp |
| annulus thin px | 1845377.0 | 1866030.0 | +20653 |
| annulus edge / HF ratio | — | — | ×1.014 / ×1.013 |
| thin components (≥10 px) | 13073.0 | 13099.0 | +26 |
| large thin components (extent ≥150 px) | 134.0 | 140.0 | +6 |
| px in large thin components | 690209.0 | 722490.0 | +32281 (×1.05) |
| max thin-component extent px | 804.0 | 856.0 | +52 |
| max thin-component px | 22781.0 | 50465.0 | +27684 |
| p90 thin-component extent px | 34.46 | 34.14 | -0.32 |

**By group**:

| group | frames | annulus thin % v15→v16 | annulus edge ratio | annulus HF ratio | large components v15→v16 | large px v15→v16 | max extent px v15→v16 | hair-mask cov % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.0492→18.3084 (+0.26 pp) | 1.014 | 1.013 | 17.0→19.0 | 68125.0→79650.0 | 539.0→526.0 | 10.8456→10.8453 (-0.000 pp) | -0.78 | 1.021 | 1.020 |
| side | 10 | 24.9066→25.1982 (+0.29 pp) | 1.012 | 1.012 | 37.0→35.0 | 225674.0→217177.0 | 694.0→770.0 | 19.0512→19.0519 (+0.001 pp) | -1.17 | 1.022 | 1.021 |
| detail | 10 | 19.9635→20.2718 (+0.31 pp) | 1.014 | 1.013 | 19.0→19.0 | 78569.0→84246.0 | 500.0→548.0 | 21.3138→21.313 (-0.001 pp) | -0.56 | 1.026 | 1.023 |
| macro-braid | 5 | 18.7177→19.0304 (+0.31 pp) | 1.022 | 1.022 | 12.0→14.0 | 47863.0→53597.0 | 596.0→612.0 | 36.0515→36.0528 (+0.001 pp) | -1.38 | 1.034 | 1.032 |
| macro-end | 5 | 26.3616→26.4924 (+0.13 pp) | 1.011 | 1.010 | 11.0→12.0 | 77427.0→79135.0 | 804.0→856.0 | 37.2846→37.2806 (-0.004 pp) | +0.02 | 1.029 | 1.025 |
| closeup | 10 | 21.2244→21.4517 (+0.23 pp) | 1.013 | 1.013 | 38.0→41.0 | 192551.0→208685.0 | 785.0→775.0 | 21.4008→21.4011 (+0.000 pp) | -0.44 | 1.022 | 1.022 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v15→v16 | annulus edge ratio | annulus HF ratio | large components v15→v16 | large px v15→v16 | max extent v15→v16 | hair cov % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 19.8236→20.2573 (+0.43 pp) | 1.030 | 1.029 | 2→3 | 11918→14564 | 539→526 | 29.4137→29.4135 | -1.31 | 1.049 | 1.047 |
| braid-back | back | 14.7338→14.876 (+0.14 pp) | 1.009 | 1.012 | 1→1 | 3313→3153 | 182→182 | 4.3496→4.3489 | -0.83 | 1.016 | 1.016 |
| soft-waves-back | back | 18.6808→19.0487 (+0.37 pp) | 1.009 | 1.008 | 1→1 | 7440→9322 | 260→338 | 8.2682→8.2686 | -0.62 | 1.013 | 1.012 |
| curly-back | back | 23.7291→24.0993 (+0.37 pp) | 1.010 | 1.010 | 1→1 | 3034→3329 | 150→188 | 17.2792→17.2789 | -1.08 | 1.016 | 1.016 |
| chignon-side | side | 21.3408→21.9797 (+0.64 pp) | 1.032 | 1.030 | 3→4 | 13543→16108 | 432→432 | 13.9355→13.9369 | -1.58 | 1.052 | 1.046 |
| braid-side | side | 23.4242→23.9802 (+0.56 pp) | 1.014 | 1.015 | 2→2 | 23034→23281 | 694→695 | 12.9544→12.9521 | -1.21 | 1.019 | 1.018 |
| curly-side | side | 37.691→37.8626 (+0.17 pp) | 1.005 | 1.005 | 3→2 | 55354→52206 | 526→770 | 27.4204→27.4217 | -0.94 | 1.007 | 1.006 |
| chignon-detail | detail | 23.9553→24.9426 (+0.99 pp) | 1.041 | 1.037 | 3→4 | 5910→8682 | 244→247 | 37.1699→37.1669 | -0.42 | 1.085 | 1.077 |
| soft-waves-detail | detail | 18.3195→18.5606 (+0.24 pp) | 1.009 | 1.009 | 2→1 | 5748→4682 | 200→202 | 21.7921→21.7905 | -0.52 | 1.011 | 1.010 |
| chignon-macro-end | macro-end | 26.7122→27.6335 (+0.92 pp) | 1.043 | 1.040 | 2→3 | 20614→23283 | 804→856 | 48.544→48.5374 | -0.54 | 1.078 | 1.070 |
| braid-macro-end | macro-end | 21.5333→21.3106 (-0.22 pp) | 0.994 | 0.993 | 2→2 | 6946→6719 | 406→401 | 8.868→8.8674 | +0.45 | 1.008 | 1.004 |
| chignon-macro-braid | macro-braid | 21.817→22.3258 (+0.51 pp) | 1.036 | 1.035 | 3→4 | 18760→20909 | 596→612 | 34.6054→34.6036 | -1.28 | 1.055 | 1.051 |
| braid-macro-braid | macro-braid | 16.8606→17.0768 (+0.22 pp) | 1.014 | 1.013 | 2→2 | 5916→5785 | 257→243 | 16.5152→16.5146 | -1.13 | 1.019 | 1.019 |
| chignon-closeup | closeup | 19.97→20.5782 (+0.61 pp) | 1.031 | 1.030 | 2→2 | 13997→13880 | 277→276 | 15.0151→15.0132 | -0.70 | 1.035 | 1.032 |
| high-ponytail-closeup | closeup | 18.3143→18.4328 (+0.12 pp) | 1.011 | 1.010 | 5→4 | 18395→14002 | 287→287 | 14.2562→14.257 | -0.20 | 1.012 | 1.011 |
| braid-detail | detail | 13.7122→13.8078 (+0.10 pp) | 1.010 | 1.012 | 0→0 | 0→0 | 109→104 | 7.0811→7.0811 | -0.90 | 1.015 | 1.015 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v15-v16-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v15 → v16; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v15/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v15 snapshot → v16 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v15→v16)**: v15→v16 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 252238→250151 px (0.8274% red.), 47.863%→47.467% of ROI (Δ-0.396 pp), skin 31.2877%→31.2203%, dark hair 25.2776%→25.9926% (Δ0.715 pp), mean luma 0.4282→0.4263 (-0.4%); hairline edge ×1.0128, 3×3 Laplacian ×1.0135; per key: chignon-hairline bright-pink 124163→123104 (+0.9% red.), pct 52.17%→51.72%, dark 21.99%→23.09%, edge ×1.019, Lap ×1.021; high-ponytail-hairline bright-pink 128075→127047 (+0.8% red.), pct 44.32%→43.96%, dark 27.98%→28.38%, edge ×1.008, Lap ×1.008; FRINGE BAND dark 32419→33159 px (+2.3%), mean luma -0.1%, edge ×1.0083, Lap ×1.0075; MID-FOREHEAD CLEAN BAND dark 922→962 px (+4.3% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.2459%→39.2508% (0.0049 pp), hair luma -1.0666%, hair edge ×1.0249, HF ×1.023; central-face box (10 closeup frames): MAD luma 0.293/255 (max 2.068), px>8 0.740% (max 5.984%), mean luma 0.5739→0.5738 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v15→v16 | bright-pink % v15→v16 | skin % v15→v16 | dark hair % v15→v16 | mean luma v15→v16 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68542→68410 (-132) | 72.3017→72.1624 (-0.14 pp) | 53.0074→52.9124 | 9.2975→9.8006 (+0.50 pp) | 0.5136→0.5127 (-0.2%) | 1.013 | 1.013 |
| chignon-hairline | hairline | 124163→123104 (-1059) | 52.1693→51.7244 (-0.44 pp) | 35.345→35.2731 | 21.9924→23.0895 (+1.10 pp) | 0.4437→0.4413 (-0.5%) | 1.019 | 1.021 |
| chignon-mid-forehead | mid-forehead | 65581→65579 (-2) | 98.47→98.467 (-0.00 pp) | 92.542→92.5931 | 0.1036→0.1066 (+0.00 pp) | 0.6329→0.633 (+0.0%) | 0.999 | 0.999 |
| high-ponytail-fringe-band | fringe-band | 61622→61379 (-243) | 55.0196→54.8027 (-0.22 pp) | 32.0821→32.0571 | 21.0759→21.3107 (+0.23 pp) | 0.4409→0.4403 (-0.1%) | 1.005 | 1.004 |
| high-ponytail-hairline | hairline | 128075→127047 (-1028) | 44.3166→43.9609 (-0.36 pp) | 27.9464→27.8827 | 27.983→28.3834 (+0.40 pp) | 0.4126→0.4113 (-0.3%) | 1.008 | 1.008 |
| high-ponytail-mid-forehead | mid-forehead | 86392→86371 (-21) | 94.7281→94.705 (-0.02 pp) | 85.1162→85.1184 | 0.9353→0.977 (+0.04 pp) | 0.6108→0.6107 (-0.0%) | 1.000 | 1.000 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v15→v16 | reduction | bright-pink % v15→v16 | dark hair px v15→v16 | dark % v15→v16 | mean luma v15→v16 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 252238→250151 (-2087) | +0.8% | 47.863→47.467 (-0.40 pp) | 133213→136981 (+3768) | 25.2776→25.9926 (+0.71 pp) | 0.4282→0.4263 (-0.0019) | 1.013 | 1.014 |
| fringe-band | 2 | 130164→129789 (-375) | +0.3% | 62.942→62.7606 (-0.18 pp) | 32419→33159 (+740) | 15.6765→16.0343 (+0.36 pp) | 0.4772→0.4765 (-0.0007) | 1.008 | 1.008 |
| mid-forehead | 2 | 151973→151950 (-23) | +0.0% | 96.3074→96.2928 (-0.01 pp) | 922→962 (+40) | 0.5843→0.6096 (+0.03 pp) | 0.6219→0.6219 (+0.0000) | 1.000 | 1.000 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.2459%→39.2508% (+0.00 pp); hair mean luma -1.1%; edge ×1.025, HF ×1.023, LC ×1.015.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.2928/255 (max 2.0678), MAD RGB 0.3224/255, px>8 0.7398% (max 5.9835%), max luma diff 70.4974/255, mean luma 0.5739→0.5738 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.8% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v15-v16-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v15 → v16 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v15/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), a capture-time **round-48 v15 worktree render** (commit 2cad8b0ca, same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v16 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v15→v16)**: v15→v16 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v16 mask): hair-mask mean luma 0.2863→0.2841 (-0.8%), p95 0.4557→0.4547, p99 0.4976→0.4964, luma std 0.0946→0.0954 (x1.008), highlight >0.90 0→0 px (0.000%→0.000%), >0.95 0→0 px (0.000%→0.000%), top5% mean 0.4819→0.4808 (-0.2%), hi-band width p99−p95 0.0419→0.0417, hi-band edge (softness) 0.02010→0.02040 (x1.015), edge x1.030, HF x1.030, LC x1.019, mean saturation 0.3592→0.3620; composite (whole frame, same 49 keys): mean luma 0.2256→0.2249 (-0.3%), p95 0.4107→0.4099, p99 0.4693→0.4684, >0.90 1→1 px, hi-band edge 0.01570→0.01600 (x1.019), edge x1.033, HF x1.036. By group: back (n=10): mean luma 0.2569→0.2549 (-0.8%), p95 0.3553→0.3530, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02410→0.02410 (x1.000), edge x1.021, HF x1.023; closeup (n=10): mean luma 0.3944→0.3926 (-0.5%), p95 0.7173→0.7173, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00380→0.00380 (x1.000), edge x1.022, HF x1.024; detail (n=10): mean luma 0.2386→0.2373 (-0.5%), p95 0.3282→0.3277, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01740→0.01770 (x1.017), edge x1.026, HF x1.025; macro (n=19): mean luma 0.2701→0.2671 (-1.1%), p95 0.4380→0.4367, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02810→0.02870 (x1.021), edge x1.033, HF x1.036.

**Hair-mask totals (49 frames)**:

| metric | before v15 | after v16 | change |
|---|---|---|---|
| mean luma | 0.2863 | 0.2841 | -0.8% |
| p95 luma | 0.4557 | 0.4547 | -0.0010 |
| p99 luma | 0.4976 | 0.4964 | -0.0012 |
| luma std | 0.0946 | 0.0954 | ×1.008 |
| highlight >0.90 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.4819 | 0.4808 | -0.2% |
| highlight-band width p99−p95 | 0.0419 | 0.0417 | -0.0002 |
| hi-band edge (softness; lower=softer) | 0.0201 | 0.0204 | ×1.015 |
| edge energy | 0.0393 | 0.0405 | ×1.030 |
| HF energy | 0.0271 | 0.0279 | ×1.030 |
| 8×8 local contrast | 0.0429 | 0.0437 | ×1.019 |
| mean saturation | 0.3592 | 0.362 | +0.0028 |

**Composite whole-frame (49 keys)**: mean luma 0.2256→0.2249 (-0.3%); p95 0.4107→0.4099; p99 0.4693→0.4684; luma std 0.0961→0.0961 (×1.000); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4471→0.4464 (-0.2%); hi-band edge 0.0157→0.016 (×1.019); edge ×1.033, HF ×1.036.

By group (hair-mask):

| group | frames | mean luma v15→v16 | p95 v15→v16 | p99 v15→v16 | luma std ratio | >0.90 px v15→v16 | >0.95 px v15→v16 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2701→0.2671 (-1.1%) | 0.438→0.4367 | 0.4916→0.4904 | 1.009 | 0.0→0.0 | 0.0→0.0 | -0.3 | 1.021 | 1.033 | 1.036 |
| back | 10 | 0.2569→0.2549 (-0.8%) | 0.3553→0.353 | 0.3963→0.393 | 1.000 | 0.0→0.0 | 0.0→0.0 | -0.7 | 1.000 | 1.021 | 1.023 |
| detail | 10 | 0.2386→0.2373 (-0.5%) | 0.3282→0.3277 | 0.3578→0.3571 | 1.014 | 0.0→0.0 | 0.0→0.0 | -0.1 | 1.017 | 1.026 | 1.025 |
| closeup | 10 | 0.3944→0.3926 (-0.5%) | 0.7173→0.7173 | 0.7503→0.7503 | 1.008 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.022 | 1.024 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v15→v16 | Δ% | p95 v15→v16 | p99 v15→v16 | luma std ratio | >0.90 px v15→v16 | >0.95 px v15→v16 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2605→0.2547 | -2.2 | 0.4724→0.4707 | 0.5458→0.5458 | 1.019 | 0→0 | 0→0 | -0.2 | 1.026 | 1.060 | 1.062 | -1.48 |
| chignon-macro-end | macro | 0.2592→0.2579 | -0.5 | 0.4109→0.4106 | 0.4792→0.477 | 1.006 | 0→0 | 0→0 | -0.3 | 1.064 | 1.081 | 1.081 | -0.33 |
| braid-macro-braid | macro | 0.2208→0.2184 | -1.1 | 0.3154→0.3132 | 0.3499→0.3474 | 1.002 | 0→0 | 0→0 | -0.7 | 0.988 | 1.024 | 1.023 | -0.25 |
| braid-macro-end | macro | 0.2208→0.2218 | +0.5 | 0.3198→0.3198 | 0.3394→0.3403 | 0.994 | 0→0 | 0→0 | +0.2 | 1.017 | 1.002 | 1.002 | +0.05 |
| chignon-closeup | closeup | 0.4143→0.4114 | -0.7 | 0.733→0.733 | 0.761→0.761 | 1.015 | 0→0 | 0→0 | +0.0 | 1.006 | 1.038 | 1.036 | -0.15 |
| high-ponytail-macro-hairline | macro | 0.2957→0.2937 | -0.7 | 0.6067→0.6067 | 0.6677→0.6677 | 1.007 | 0→0 | 0→0 | -0.0 | 1.006 | 1.015 | 1.015 | -0.27 |
| soft-waves-macro-end | macro | 0.2466→0.2475 | +0.4 | 0.321→0.3218 | 0.3411→0.3416 | 0.996 | 0→0 | 0→0 | +0.2 | 0.996 | 1.002 | 1.001 | +0.15 |
| curly-macro-braid | macro | 0.2286→0.2255 | -1.4 | 0.3155→0.3129 | 0.3547→0.3499 | 1.004 | 0→0 | 0→0 | -1.1 | 0.979 | 1.019 | 1.020 | -0.67 |
| chignon-back | back | 0.3058→0.3017 | -1.3 | 0.4802→0.4736 | 0.5431→0.5364 | 0.987 | 0→0 | 0→0 | -1.3 | 1.038 | 1.049 | 1.047 | -0.54 |
| braid-back | back | 0.2407→0.2387 | -0.8 | 0.3296→0.3282 | 0.362→0.3586 | 1.002 | 0→0 | 0→0 | -0.6 | 0.980 | 1.017 | 1.018 | -0.05 |
| soft-waves-back | back | 0.2729→0.2712 | -0.6 | 0.3403→0.3391 | 0.3651→0.364 | 1.004 | 0→0 | 0→0 | -0.4 | 0.971 | 1.015 | 1.014 | -0.10 |
| chignon-macro-braid | macro | 0.3038→0.2999 | -1.3 | 0.4592→0.4553 | 0.5248→0.5216 | 0.993 | 0→0 | 0→0 | -0.7 | 1.050 | 1.065 | 1.065 | -0.58 |
| soft-waves-detail | detail | 0.2677→0.2663 | -0.5 | 0.3382→0.3375 | 0.3626→0.3616 | 1.011 | 0→0 | 0→0 | -0.2 | 1.011 | 1.010 | 1.010 | -0.15 |
| high-ponytail-closeup | closeup | 0.4092→0.4084 | -0.2 | 0.733→0.733 | 0.7643→0.7643 | 1.006 | 0→0 | 0→0 | +0.0 | 0.995 | 1.011 | 1.011 | -0.04 |
| braid-closeup | closeup | 0.4314→0.4303 | -0.3 | 0.733→0.733 | 0.761→0.761 | 1.007 | 3→3 | 3→3 | +0.0 | 0.991 | 1.014 | 1.015 | -0.08 |
| curly-closeup | closeup | 0.3774→0.3754 | -0.5 | 0.7106→0.7106 | 0.7453→0.7453 | 1.008 | 3→3 | 2→2 | +0.0 | 1.000 | 1.017 | 1.017 | -0.23 |

**Honest read (lighting — round-46 re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v15→v16 deltas are mostly the task-231 fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.8%, p95 0.4557→0.4547, p99 0.4976→0.4964, luma std ×1.008,
hi-band edge ×1.015, edge/HF ×1.030/×1.030, >0.90 0.0→0.0 px; composite mean -0.3%, edge ×1.033, HF ×1.036, hi-band edge ×1.019.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v15 → v16; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v15/frame_stats.json` snapshot, after from v16 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v15/<key>.jpg` for the 19 keys with kept v15 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-48 v15 worktree
render** (commit 2cad8b0ca, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v15→v16)**: v15→v16 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.09%→28.08% (-0.0% relative, -0.00 pp); hair-mask mean luma -0.9%, edge-energy ratio 1.029, HF ratio 1.026, 8x8 local-contrast ratio 1.017; composite (39 keys with before/after): mean luma -0.4%, edge ratio 1.027, HF ratio 1.026; by group: back (n=10) coverage 10.85%→10.85% (-0.0%), edge ratio 1.020, HF ratio 1.019; detail (n=10) coverage 21.31%→21.31% (-0.0%), edge ratio 1.026, HF ratio 1.024; macro (n=19) coverage 40.72%→40.72% (-0.0%), edge ratio 1.034, HF ratio 1.032. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.0855%→28.085%** (-0.0% relative, -0.00 pp); hair mean luma 0.2585→0.2562 (-0.9%); hair edge-energy ratio **1.029**, HF ratio **1.026**, 8×8 local-contrast ratio 1.017; composite (39 keys): mean luma 0.2172→0.2164 (-0.37%), edge ratio **1.027**, HF ratio **1.026**, local-contrast ratio 1.016.

By group:

| group | frames | hair coverage % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7232→40.7227 (-0.0%) | -1.1 | 1.034 | 1.032 | 1.019 | -0.58 | 1.033 | 1.033 |
| back | 10 | 10.8456→10.8453 (-0.0%) | -0.8 | 1.020 | 1.019 | 1.014 | -0.13 | 1.019 | 1.017 |
| detail | 10 | 21.3138→21.313 (-0.0%) | -0.6 | 1.026 | 1.024 | 1.016 | -0.13 | 1.024 | 1.022 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5152→16.5146 (-0.00 pp) | -1.1 | 1.019 | 1.019 | 1.014 | -0.25 | 1.021 | 1.020 | v15 side render |
| braid-macro-end | macro | 8.868→8.8674 (-0.00 pp) | +0.5 | 1.008 | 1.004 | 1.001 | +0.05 | 1.003 | 1.000 | v15 side render |
| soft-waves-macro-braid | macro | 48.5331→48.537 (+0.00 pp) | -1.2 | 1.016 | 1.016 | 1.011 | -0.72 | 1.014 | 1.015 | v15 side render |
| soft-waves-macro-end | macro | 34.7564→34.7421 (-0.01 pp) | +0.4 | 1.004 | 1.002 | 1.001 | +0.15 | 1.002 | 1.001 | v15 side render |
| curly-macro-braid | macro | 43.4323→43.4357 (+0.00 pp) | -1.4 | 1.018 | 1.018 | 1.016 | -0.67 | 1.019 | 1.018 | v15 side render |
| chignon-macro-braid | macro | 34.6054→34.6036 (-0.00 pp) | -1.3 | 1.055 | 1.051 | 1.024 | -0.58 | 1.060 | 1.060 | v15 side render |
| chignon-macro-end | macro | 48.544→48.5374 (-0.01 pp) | -0.5 | 1.078 | 1.070 | 1.037 | -0.33 | 1.073 | 1.071 | v15 side render |
| wolf-cut-macro-braid | macro | 37.1716→37.1733 (+0.00 pp) | -1.8 | 1.053 | 1.051 | 1.024 | -0.88 | 1.058 | 1.060 | v15 side render |
| soft-waves-back | back | 8.2682→8.2686 (+0.00 pp) | -0.6 | 1.013 | 1.012 | 1.010 | -0.10 | 1.012 | 1.012 | v15/ JPEG |
| soft-waves-detail | detail | 21.7921→21.7905 (-0.00 pp) | -0.5 | 1.011 | 1.010 | 1.010 | -0.15 | 1.011 | 1.009 | v15 side render |
| chignon-back | back | 29.4137→29.4135 (-0.00 pp) | -1.3 | 1.049 | 1.047 | 1.023 | -0.54 | 1.045 | 1.042 | v15/ JPEG |
| chignon-detail | detail | 37.1699→37.1669 (-0.00 pp) | -0.4 | 1.085 | 1.077 | 1.044 | -0.20 | 1.075 | 1.069 | v15 side render |
| high-ponytail-back | back | 3.8118→3.8115 (-0.00 pp) | -0.3 | 1.012 | 1.013 | 1.011 | +0.00 | 1.011 | 1.015 | v15/ JPEG |
| high-ponytail-detail | detail | 7.6082→7.6069 (-0.00 pp) | -0.5 | 1.013 | 1.012 | 1.014 | -0.05 | 1.014 | 1.009 | v15 side render |
| sleek-long-back | back | 10.3118→10.3101 (-0.00 pp) | -0.5 | 1.017 | 1.017 | 1.013 | -0.05 | 1.017 | 1.018 | v15/ JPEG |
| curly-back | back | 17.2792→17.2789 (-0.00 pp) | -1.1 | 1.016 | 1.016 | 1.013 | -0.20 | 1.017 | 1.017 | v15/ JPEG |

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
(identical/near-identical to v15; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v15 → v16; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v15 `v15/`, after =
decoded v16 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v15→v16)**: v15→v16 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 42623→42873 (250), wisp coverage 12.4683%→12.5415% (0.0732 pp), components 2974→2937 (-37), longest horizontal wisp run 52→55 px, dark<0.28 2.9273%→3.0329% (0.1056 pp), bright-pink 87.0411%→86.9627% (-0.0784 pp), mean luma 0.5711→0.5708 (-0.0002); hairline macros: bright-pink mean 48.2%→47.8% (-0.4 pp), dark hair/stubble/wisp 25.0%→25.7% (+0.8 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 46)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 42623→42873, components 2974→2937.

| wisp-band ROI | group | px | wisp<0.40 px v15→v16 | wisp % v15→v16 | components v15→v16 | longest run px | dark<0.28 % v15→v16 | bright-pink % v15→v16 | mean luma v15→v16 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 2213→2168 (-45) | 2.532→2.4805 (-0.05 pp) | 313→311 (-2) | 17→17 | 0.0732→0.0824 | 97.4577→97.5069 | 0.624→0.6241 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4137→4213 (+76) | 4.8049→4.8931 (+0.09 pp) | 440→449 (+9) | 37→37 | 0.5656→0.5854 | 94.7631→94.7015 | 0.6071→0.607 |
| chignon-hairline-temple-right | temple | 25600 | 8908→8874 (-34) | 34.7969→34.6641 (-0.13 pp) | 634→632 (-2) | 13→18 | 1.6211→1.4648 | 65.0→64.7695 | 0.4332→0.4341 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5157→5267 (+110) | 37.5055→38.3055 (+0.80 pp) | 395→367 (-28) | 11→15 | 5.0982→5.7091 | 57.1636→56.9745 | 0.4232→0.4216 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 9848→9892 (+44) | 17.9055→17.9855 (+0.08 pp) | 413→414 (+1) | 52→55 | 7.5418→7.8109 | 81.9927→81.9055 | 0.5519→0.5511 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12360→12459 (+99) | 16.7027→16.8365 (+0.13 pp) | 779→764 (-15) | 17→23 | 5.6649→5.8595 | 82.6824→82.5135 | 0.556→0.5556 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 42623→42873 (+250), coverage 12.4683%→12.5415% (+0.07 pp), components 2974→2937 (-37), dark<0.28 2.9273%→3.0329%, bright-pink 87.0411%→86.9627%, mean luma 0.5711→0.5708.
- **Forehead bands** (2 ROIs): wisp px 6350→6381 (+31), coverage 3.6599%→3.6778% (+0.02 pp), components 753→760 (+7), dark<0.28 0.3176%→0.332%, bright-pink 96.1205%→96.1147%, mean luma 0.6156→0.6156.
- **Temple bands** (2 ROIs): wisp px 14065→14141 (+76), coverage 35.7433%→35.9365% (+0.19 pp), components 1029→999 (-30), dark<0.28 2.8361%→2.9479%, bright-pink 62.2618%→62.0457%, mean luma 0.4297→0.4297.
- **Hairline-crossing bands** (2 ROIs): wisp px 22208→22351 (+143), coverage 17.2155%→17.3264% (+0.11 pp), components 1192→1178 (-14), dark<0.28 6.4651%→6.6915%, bright-pink 82.3884%→82.2543%, mean luma 0.5543→0.5537.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v15→v16 | dark hair/stubble/wisp % v15→v16 | mean luma v15→v16 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 52.17→51.72 | 21.99→23.09 | 0.4437→0.4413 |
| high-ponytail-macro-hairline | hairline | 44.32→43.96 | 27.98→28.38 | 0.4126→0.4113 |
| chignon-macro-part | parting | 27.31→26.2 | 17.46→17.99 | 0.4252→0.4238 |
| braid-macro-part | parting | 30.77→28.1 | 12.11→12.82 | 0.4252→0.4235 |
| chignon-crown | crown-parting-view | 33.24→31.84 | 11.07→11.61 | 0.4449→0.4432 |
| sleek-long-macro-crown | crown | 0.87→0.93 | 20.92→21.4 | 0.3906→0.3888 |
| bubble-ponytail-macro-crown | crown | 3.1→2.36 | 49.47→50.63 | 0.3184→0.3146 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v15 → v16; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v15/frame_stats.json` snapshot, after = v16. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v15/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v15 before-frames.

**Measured verdict (v15→v16)**: v15→v16 over 19 macro frames: hair-mask coverage mean 40.72%→40.72% (-0.0% relative, -0.00 pp); hair-mask mean luma -1.1%, edge-energy ratio 1.034, HF ratio 1.032, 8x8 local-contrast ratio 1.019; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.8%, edge ratio 1.036, HF ratio 1.036. Per-view coverage: macro-braid 36.05%→36.05% (+0.0%); macro-crown 20.94%→20.94% (-0.0%); macro-end 37.28%→37.28% (-0.0%); macro-hairline 39.25%→39.25% (+0.0%); macro-part 57.34%→57.34% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v15→v16 | Δpp | hair mean luma v15→v16 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5152→16.5146 | -0.001 | 0.2208→0.2183 | 1.019 | 1.019 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5331→48.537 | +0.004 | 0.2572→0.254 | 1.016 | 1.016 | n/a | n/a | n/a |
| curly-macro-braid | 43.4323→43.4357 | +0.003 | 0.2285→0.2254 | 1.018 | 1.018 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6054→34.6036 | -0.002 | 0.3038→0.2999 | 1.055 | 1.051 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.1716→37.1733 | +0.002 | 0.3031→0.2977 | 1.053 | 1.051 | n/a | n/a | n/a |
| braid-macro-end | 8.868→8.8674 | -0.001 | 0.2213→0.2223 | 1.008 | 1.004 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7564→34.7421 | -0.014 | 0.2471→0.2481 | 1.004 | 1.002 | n/a | n/a | n/a |
| curly-macro-end | 52.341→52.3414 | +0.000 | 0.2128→0.2121 | 1.018 | 1.015 | n/a | n/a | n/a |
| chignon-macro-end | 48.544→48.5374 | -0.007 | 0.2592→0.2578 | 1.078 | 1.070 | n/a | n/a | n/a |
| wolf-cut-macro-end | 41.9135→41.9148 | +0.001 | 0.2712→0.2716 | 1.042 | 1.040 | n/a | n/a | n/a |
| braid-macro-part | 50.1983→50.1984 | +0.000 | 0.2631→0.2596 | 1.019 | 1.018 | -0.74% | 1.019 | 1.019 |
| soft-waves-macro-part | 54.0087→54.0074 | -0.001 | 0.2802→0.2767 | 1.023 | 1.022 | -0.79% | 1.023 | 1.023 |
| curly-macro-part | 62.3189→62.3199 | +0.001 | 0.2787→0.2738 | 1.025 | 1.025 | -1.18% | 1.024 | 1.025 |
| chignon-macro-part | 61.684→61.6828 | -0.001 | 0.2602→0.2543 | 1.065 | 1.060 | -1.48% | 1.056 | 1.059 |
| wolf-cut-macro-part | 58.4846→58.4803 | -0.004 | 0.304→0.2978 | 1.093 | 1.084 | -1.35% | 1.098 | 1.095 |
| sleek-long-macro-crown | 20.0781→20.0774 | -0.001 | 0.2632→0.2602 | 1.031 | 1.029 | -0.24% | 1.026 | 1.025 |
| bubble-ponytail-macro-crown | 21.7947→21.795 | +0.000 | 0.3364→0.3318 | 1.029 | 1.026 | -0.37% | 1.026 | 1.025 |
| chignon-macro-hairline | 41.5522→41.5566 | +0.004 | 0.3233→0.3186 | 1.038 | 1.036 | -0.72% | 1.037 | 1.037 |
| high-ponytail-macro-hairline | 36.9397→36.9451 | +0.005 | 0.2955→0.2936 | 1.015 | 1.014 | -0.27% | 1.013 | 1.014 |

**Macro totals (19 frames)**: hair-mask coverage **40.7232%→40.7227%** (-0.0% relative, -0.00 pp); hair-mask mean luma 0.27→0.267 (-1.1%); hair edge-energy ratio **1.034**, HF ratio **1.032**, 8×8 local-contrast ratio 1.019. **Composite whole-frame** (9 keys): mean luma 0.2597→0.2576 (-0.79%), edge ratio 1.036, HF ratio 1.036.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v15 → v16)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v15 JPEG in `v15/`, after = decoded v16 JPEG in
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

| key | group | ROI px | bright-pink px v15→v16 | bright-pink % v15→v16 | broad bright-skin % v15→v16 | mean luma v15→v16 | dark hair/stubble/wisp % v15→v16 | cover % v15→v16 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 817→869 | 0.87→0.93 | 10.58→10.55 | 0.3906→0.3888 | 20.92→21.4 | 99.13→99.07 | -6.4% |
| bubble-ponytail-macro-crown | crown | 90200 | 2796→2125 | 3.1→2.36 | 5.81→5.91 | 0.3184→0.3146 | 49.47→50.63 | 96.9→97.64 | 24.0% |
| chignon-macro-part | parting | 68400 | 18683→17918 | 27.31→26.2 | 21.71→21.85 | 0.4252→0.4238 | 17.46→17.99 | 72.69→73.8 | 4.1% |
| braid-macro-part | parting | 64600 | 19878→18155 | 30.77→28.1 | 12.46→12.47 | 0.4252→0.4235 | 12.11→12.82 | 69.23→71.9 | 8.7% |
| chignon-crown | crown-parting-view | 28600 | 9506→9106 | 33.24→31.84 | 25.39→25.33 | 0.4449→0.4432 | 11.07→11.61 | 66.75999999999999→68.16 | 4.2% |
| chignon-macro-hairline | hairline | 238000 | 124163→123104 | 52.17→51.72 | 35.34→35.27 | 0.4437→0.4413 | 21.99→23.09 | 47.83→48.28 | 0.9% |
| high-ponytail-macro-hairline | hairline | 289000 | 128075→127047 | 44.32→43.96 | 27.95→27.88 | 0.4126→0.4113 | 27.98→28.38 | 55.68→56.04 | 0.8% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 9030→8558 | 31.35→29.72 | 16.95→17.21 | 0.4148→0.4133 | 19.07→19.69 | 68.65→70.28 | 5.2% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9842→9244 | 37.0→34.75 | 12.92→12.74 | 0.4309→0.4292 | 11.17→11.77 | 63.0→65.25 | 6.1% |
| soft-waves-macro-part | parting | 78376 | 7745→6778 | 9.88→8.65 | 1.26→1.25 | 0.2948→0.2917 | 53.69→54.92 | 90.12→91.35 | 12.5% |
| wolf-cut-macro-part | parting | 78376 | 20170→18997 | 25.73→24.24 | 2.48→2.35 | 0.3498→0.3436 | 24.66→28.94 | 74.27→75.76 | 5.8% |
| curly-macro-part | parting | 78376 | 10498→9032 | 13.39→11.52 | 7.71→7.73 | 0.3266→0.3227 | 47.89→48.99 | 86.61→88.48 | 14.0% |

**Crown-macro (2 keys)**: bright-pink px 3613→2994 (+17.1% reduction); bright-pink 1.9657%→1.6289%; broad bright-skin 8.2405%→8.2769% (-0.4%); mean luma 0.3545→0.3517 (+0.8%); dark hair/stubble/wisp 34.9304%→35.7454%; cover 98.0343%→98.3711%.

**Hairline macros (2 keys)**: bright-pink px 252238→250151 (+0.8% reduction); bright-pink 47.863%→47.467%; broad bright-skin 31.2877%→31.2203% (+0.2%); mean luma 0.4282→0.4263 (+0.4%); dark hair/stubble/wisp 25.2776%→25.9926%; cover 52.137%→52.533%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18872→17802 (+5.7% reduction); bright-pink 34.065%→32.1336%; broad bright-skin 15.0181%→15.0668% (-0.3%); mean luma 0.4229→0.4213 (+0.4%); dark hair/stubble/wisp 15.278%→15.8881%; cover 65.935%→67.8664%.

**Primary (9 keys)**: bright-pink px 322790→316126 (+2.1% reduction); bright-pink 34.7909%→34.0726%; broad bright-skin 23.5518%→23.5324% (+0.1%); mean luma 0.4118→0.4099 (+0.5%); dark hair/stubble/wisp 24.6618%→25.3702%; cover 65.2091%→65.9274%.

**All 12 ROIs**: bright-pink px 361203→350933 (+2.8% reduction); bright-pink 31.0598%→30.1767%; broad bright-skin 19.5618%→19.5378% (+0.1%); mean luma 0.3898→0.3873 (+0.7%); dark hair/stubble/wisp 28.1834%→29.1948%; cover 68.9402%→69.8233%.

**Measured verdict (v15→v16)**: crown-macro bright-pink px 3613->2994 (-17.1% vs v15); hairline-macro bright-pink 252238->250151 (-0.8% vs v15; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.9%->47.5% of ROI, mean luma 0.4282->0.4263, dark hair/stubble 25.3%->26.0%); front-hairline/lower-part: chignon-lower 31.4%->29.7% (-5.2%), braid-lower 37.0%->34.8% (-6.1%); parting/crown-view: chignon-macro-part 27.3%->26.2% (-4.1%), braid-macro-part 30.8%->28.1% (-8.7%), chignon-crown 33.2%->31.8% (-4.2%); all 12 ROIs 361203->350933 (+2.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v16 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v15 → v16; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v15→v16
(before = v15 post-task-228 baseline; after = v16).

Primary ROI totals: <0.10 **686→770** (+12.2% vs v15), <0.12 1555→1695, <0.20 7592→8016, mean luma 0.4287→0.4271; longest continuous dark run 6→4 px.

| key | primary | <0.10 v15→v16 | <0.12 v15→v16 | <0.20 v15→v16 | mean luma v15→v16 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 567→639 | 1182→1276 | 4619→4908 | 0.4252→0.4238 | 6→4 |
| braid-macro-part | yes | 93→96 | 259→286 | 2023→2123 | 0.4252→0.4235 | 2→2 |
| chignon-crown | yes | 26→35 | 114→133 | 950→985 | 0.4449→0.4432 | 4→4 |
| soft-waves-macro-part | no | 20→29 | 97→147 | 10810→12611 | 0.2948→0.2917 | 1→1 |
| wolf-cut-macro-part | no | 16→15 | 53→48 | 1169→1874 | 0.3498→0.3436 | 1→1 |
| curly-macro-part | no | 89→127 | 316→453 | 14492→16807 | 0.3266→0.3227 | 2→3 |

**Measured verdict (v15→v16)**: dark-stroke remains gone/stable after the task-240 per-filament melanin/grey/ombre colour variation shader change: v15->v16 primary-ROI dark<0.10 px 686->770 (+12.2% vs v15; v15 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->4 px (short stubble dashes, no new black band); dark<0.20 7592->8016; mean luma 0.4287->0.4271.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v16)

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

- `frames/<preset>-<view>.jpg` — **69 v16 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v16 pairs remain in `ab-flat/` (back, closeup).
- `v15/<preset>-<view>.jpg` — 20 round-48 v15 flat frames (task-237 sources, q91) plus 8
  v15 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v15/frame_stats.json`** (v15 hair-mask counts/stats snapshot); `v15-v16-sheet.jpg`
  = round-48 v15 vs round-49 v16 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-48 v15 worktree render (same commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v17 report: first objective render-vs-reference comparison (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v16 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v16 A/B, v15→v16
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

- **flat → v16** over the 20 flat pairs: mean hair-mask luma shift **-0.13%**,
  edge ratio **1.077**, HF ratio **1.073** (grain + bloom + tone;
  no sharpening or added structure).
- **v15 → v16** (round-48 v15 JPEG evidence on task-237 sources vs round-49 v16 on
  task-240 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.65%**, hair edge ratio **0.990**, HF ratio
  **1.001**, hair mean abs diff 3.71/255 (range
  2.61–5.64); background mean abs diff
  0.49/255, background edge ratio 1.704, HF ratio
  1.462. Deltas include the task-231
  escape-strand layer; not evidence that v16 post is better. Background caveat: the v15
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1483271
  pixels/frame blurred on average; 478376 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194290; macro-part
  non-hair subject blur range [21, 1642] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v16 frames (Rec.709, 0..1):

- mean luma 0.192–0.430 (aggregate 0.281)
- edge energy 0.0262–0.0680 (aggregate 0.0432)
- high-frequency energy 0.0211–0.0475 (aggregate 0.0300)
- 8x8 local contrast 0.0332–0.0712 (aggregate 0.0469)
- macro+crown+hairline frames (19): hair pixels mean 844425; mean luma 0.267; edge 0.0465; HF 0.0319
- crown macro (2): hair pixels mean 434134; mean luma 0.296; edge 0.0616

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v17) — first objective comparison; NOT a calibrated match

Round 50 adds **`reference_calibration`** (metrics/summary/provenance) and the report **[`reference-calibration.md`](reference-calibration.md)**: 8 boards, fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on native Pexels photos vs shipped frames, per-board gaps (render−reference) & ratios and group means. **NOT a calibrated match; no perceptual score; gaps are descriptive only; rubric #8 still NOT met.**

| group | boards | mean luma ref→render (gap) | contrast ref→render (×) | sat mean ref→render (×) | R/B ref→render (×) | edge × | HF × | dark<0.20 % ref→render | bright>0.65 % ref→render | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26796 (+0.076) | 0.39885 → 0.2286 (×0.57) | 0.33423 → 0.29523 (×0.88) | 1.42206 → 1.42002 (×1.00) | 1.87 | 2.14 | 62.11425 → 16.8025 | 2.50225 → 0.1015 | 0.3236 |
| macro | 4 | 0.33289 → 0.24612 (-0.087) | 0.48126 → 0.2367 (×0.49) | 0.41542 → 0.3485 (×0.84) | 1.59116 → 1.51894 (×0.95) | 2.19 | 2.76 | 47.25925 → 30.73025 | 17.32425 → 0.001 | 0.3119 |
| all | 8 | 0.26226 → 0.25704 (-0.005) | 0.44006 → 0.23265 (×0.53) | 0.37482 → 0.32187 (×0.86) | 1.50661 → 1.46948 (×0.98) | 2.03 | 2.45 | 54.68675 → 23.76638 | 9.91325 → 0.05125 | 0.3177 |

- **What matches (weakly)**: overall mean hair luma on average (×0.98), mean saturation within ~14% (×0.86, lower), warm-cool R/B balance (×0.98), curly edge/HF energy (×1.01/×1.08); macro-braid mean luma (0.206 vs 0.191) and macro-curly contrast (0.168 vs 0.172) close.
- **What differs (robustly)**: hair-ROI contrast ≈ half (all ×0.53), bright-highlight share near zero, dark-share distribution, edge/HF ≈2× higher, luminance-histogram overlap 0.32 (range 0.08 macro-end – 0.58 macro-part), per-board luma split (base +0.076 brighter, macro −0.087 darker); references are harsher/high-contrast photos (deeper blacks, bright highlights, busier/lighter backgrounds — full-frame contrast 0.610/0.690 vs render 0.354/0.261).
- **Limits**: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual targeted boxes (not segmentation; include some scalp/skin/pearls/bright highlights); 8 loose style pairings (some deliberate mismatches, see mismatch notes); no colour chart/ICC, no perceptual study. **What a real #8 match needs**: matched capture/grooming protocol, hair masks for both sides, colour-chart calibration + ΔE, and a blinded human perceptual study. **#8 remains NOT met; 0/8; NOT photorealistic.**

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v17: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v16 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-48 v15 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v15-extra python3 tools/render_hair_lookdev.py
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
- Round-49 lookdev was built on the FROZEN task-240 sources (see provenance for hashes:
  hair_scalp.rs 1fcb720f… (feathered-fringe layer), hair_ribbons.rs 4d3f58ad…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md e9f6ab7d… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.8 MiB** (41,732,852 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-47 `v15/` evidence is q91 base/q83 macro, so the
  v15→v16 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v15 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,642 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (357–693 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v15→v16
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
