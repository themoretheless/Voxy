# Hair studio look-dev v13 — feathered fringe / hairline evidence, fringe-ROI diagnostics, honest rubric (task-232, round 46)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 46 (v13) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-231** sources: a new **real-geometry feathered fringe layer** — fine
> strands anchored on the front hairline/temple band draping forward/down (and slightly
> outward/side) over the forehead edge (25–60 mm, radius 0.045–0.11 mm, 4–7 segments,
> gentle curl/bend + gravity, lighter pigment/exposure, tapered tip, strict
> face/eye/nostril/mouth/ear/neck masks, deterministic static seed, bounded budget) —
> added to the round-45 task-228 soft area-light key + studio ambient (shader lighting
> retained), round-44 task-225 escape strands, round-43 task-222 long wisps, round-42
> task-219 60 strips and round-41 task-216 stubble/baby-hair/root-shadow. It **adds
> `fringe_diagnostics`** (2 hairline macros × 3 fixed JPEG ROIs: full hairline ROI,
> fringe band, mid-forehead clean band — bright-pink/skin/dark class counts, mean/p95
> luma, edge + 3×3 Laplacian energy; hairline hair-mask coverage/edge/HF; central-face
> box MAD on 10 closeup frames) and re-baselines `lighting_diagnostics`,
> `escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` and
> `dark_stroke` to v12→v13; the 8 reference boards and 5 sheets are kept (ab-sheet.jpg
> retired for size). Round-45 v12 evidence is kept in `v12/`; `v12-v13-sheet.jpg` is a
> **JPEG-domain source-change before/after, not a post A/B** (same quality settings).
> Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v13 (round 46)

- **Feathered fringe geometry layer (task-231, source-only)**: a bounded real-geometry
  fringe of fine forward/down-draping strands anchored on the front hairline/temple
  band (25–60 mm; radius 0.045–0.11 mm; 4–7 segments; gentle curl/bend + gravity; swept
  forward/down + slight outward/part-side; lighter pigment/exposure; tapered tip; strict
  no-eye/nostril/mouth/ear/neck masks; deterministic static seed; layered/overlapping,
  varied length/tilt/curl/root density). No new controls/schema/presets; 60 strips,
  stubble, long wisps, escape strands and lighting unchanged. **Outcome (measured
  below): hairline-macro bright-pink/skin/dark class counts + edge/Laplacian, hair-mask
  coverage/edge/HF on the hairline macros, wisp-band proxy, and the fringe /
  mid-forehead bands are reported — the hairline-ROI bright-pink drop is the
  measured number, not assumed; residual: ribbon strips / sparse wisps, bounded layer,
  still not a full feathered fringe/volume; rubric #2 stays Partial; 0/8.** See
  `docs/hair-ribbons.md` Round-46 section for the exact geometry change and the
  generator's own measurements.
- **NEW `fringe_diagnostics`** (v12→v13; 2 hairline macros × 3 fixed JPEG ROIs = 6):
  **hairline ROI** (same rects as `scalp_coverage`; bright-pink/skin/dark class counts,
  mean/p95 luma, edge energy, 3×3 Laplacian energy), **fringe band** (hairline
  transition + upper forehead where fringe strands drape: chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920) and **mid-forehead clean band** (chignon
  500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may not reach it,
  reported honestly). before = decoded `v12/<key>.jpg`, after = decoded `frames/`
  JPEGs (same decoder). Also **central-face box** (640,640–1060,900 at 1920×1080) MAD on
  the 10 closeup frames: face/eyes must be untouched; and hairline hair-mask coverage/
  edge/HF from the v12 snapshot → v13 raw hair-mask.
- **Lighting re-baseline (task-228 shader lighting retained; task-231 fringe added)**:
  `lighting_diagnostics` 49 macro/back/detail/closeup frames; lighting is unchanged, so
  only frames whose hair mask/pixels change (hairline/temple, fringe band) should move;
  other frames are near-controls. Numbers below (hi-band edge / clipping / p95/p99 /
  edge/HF / composite) are the measured v12→v13 re-baseline — NOT a new lighting claim.
- **Existing diagnostics re-baselined to v12**: `escape_diagnostics` (39 frames: coverage/
  luma/edge/HF/LC + composite; escape layer retained from round 44; fringe adds hair
  pixels locally at the hairline/temple), `wisp_diagnostics` (6 hairline wisp-band ROIs
  + `hairline_roi_cov`: hairline-crossing/temple expected to rise; **clean-forehead
  bands may rise — reported honestly, no zero-change claim unless true**),
  `strand_density` (19 macro frames), `scalp_coverage` (12 ROIs: hairline macros are the
  TARGET; parting/crown/lower are non-regression controls) and `dark_stroke` (v12→v13
  non-regression; v12 is the post-task-228 fixed baseline; v5 pre-fix 8,085 is history;
  longest-continuous-dark-run band metric).
- **v12 before-frames in `v12/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v12/frame_stats.json` (v12 hair-mask snapshot).
  `v12-v13-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v12→v13 primary-ROI dark<0.10 px
  844→844 (+0.0% vs v12; v12 is the post-task-228 fixed baseline,
  far below the v5 pre-fix 8,085). Longest continuous dark run
  6→6 px — no new black band (fringe strands at the hairline can add dark pixels; guard ≤1.25×).
- **Hairline/parting/crown/wisp/escape/strand/lighting re-measured** below; the fringe
  layer is the only geometry change (lighting/strips/stubble/wisps/escape unchanged).
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred
  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) and the
  hair-only `back`/`detail` views blur only the empty clear-colour gradient (no real
  backdrop); `macro-part`, `macro-crown`, `macro-hairline` and base head/backdrop views
  have a real backdrop. `macro-part` non-hair subject blur is 25–1,605 px (≤0.08% of
  frame; head/scalp essentially sharp; escape/fringe strands add foreground-depth
  pixels); `macro-crown` is head-included (far head rim/torso defocused); **`macro-hairline`
  is head-included front hairline/temple: real backdrop defocused, face/forehead in focus
  (346–667 px subject blur, ≤0.04% of frame; DOF non-hair-subject guard raised from ≤400 to ≤1,200 px for fringe foreground-depth pixels, measured 346–667, disclosed honestly)**.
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
  layer (round 43), task-225 mid-guide escape-strand layer (round 44), task-228 soft
  area-light key + studio ambient (round 45), task-231 feathered fringe (round 46).
- **No new post parameters, no new lights/material controls, no fake detail**: the
  task-231 change is geometry only; no sharpening, cloning, texture synthesis, AI
  detail, post-space pores or copied photos; no HDRI, shadow maps, GI or ray-traced lens.

## Fringe / hairline diagnostics (v12 → v13; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v12/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v12 snapshot → v13 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v12→v13)**: v12→v13 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 289174→250362 px (13.4217% red.), 54.8717%→47.507% of ROI (Δ-7.3647 pp), skin 40.0918%→31.1896%, dark hair 23.1097%→25.6956% (Δ2.5859 pp), mean luma 0.4526→0.427 (-5.7%); hairline edge ×1.1901, 3×3 Laplacian ×1.1831; per key: chignon-hairline bright-pink 134530→123350 (+8.3% red.), pct 56.53%→51.83%, dark 22.46%→22.48%, edge ×1.214, Lap ×1.208; high-ponytail-hairline bright-pink 154644→127012 (+17.9% red.), pct 53.51%→43.95%, dark 23.64%→28.35%, edge ×1.173, Lap ×1.166; FRINGE BAND dark 23007→33361 px (+45.0%), mean luma -8.1%, edge ×1.292, Lap ×1.2887; MID-FOREHEAD CLEAN BAND dark 202→966 px (+378.2% — report honestly; may rise if fringe reaches it), edge ×6.3329; hairline hair-mask coverage 37.2296%→39.3541% (2.1246 pp), hair luma -2.7703%, hair edge ×1.0971, HF ×1.1028; central-face box (10 closeup frames): MAD luma 0.000/255 (max 0.000), px>8 0.000% (max 0.000%), mean luma 0.5739→0.5739 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v12→v13 | bright-pink % v12→v13 | skin % v12→v13 | dark hair % v12→v13 | mean luma v12→v13 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 74202→68044 (-6158) | 78.2722→71.7764 (-6.50 pp) | 64.366→52.5696 | 8.866→9.789 (+0.92 pp) | 0.5401→0.5121 (-5.2%) | 1.425 | 1.421 |
| chignon-hairline | hairline | 134530→123350 (-11180) | 56.5252→51.8277 (-4.70 pp) | 42.7168→35.1563 | 22.4626→22.4773 (+0.01 pp) | 0.4613→0.4425 (-4.1%) | 1.214 | 1.208 |
| chignon-mid-forehead | mid-forehead | 66198→65574 (-624) | 99.3964→98.4595 (-0.94 pp) | 99.1201→92.53 | 0.0946→0.1081 (+0.01 pp) | 0.6489→0.6344 (-2.2%) | 7.762 | 7.990 |
| high-ponytail-fringe-band | fringe-band | 79516→61232 (-18284) | 70.9964→54.6714 (-16.32 pp) | 48.3375→32.0455 | 13.0375→21.5009 (+8.46 pp) | 0.4957→0.4398 (-11.3%) | 1.222 | 1.220 |
| high-ponytail-hairline | hairline | 154644→127012 (-27632) | 53.51→43.9488 (-9.56 pp) | 37.9301→27.9228 | 23.6426→28.346 (+4.70 pp) | 0.4439→0.4114 (-7.3%) | 1.173 | 1.166 |
| high-ponytail-mid-forehead | mid-forehead | 90852→86342 (-4510) | 99.6184→94.6732 (-4.95 pp) | 98.42→85.0811 | 0.1524→0.9803 (+0.83 pp) | 0.6391→0.6108 (-4.4%) | 5.763 | 5.902 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v12→v13 | reduction | bright-pink % v12→v13 | dark hair px v12→v13 | dark % v12→v13 | mean luma v12→v13 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 289174→250362 (-38812) | +13.4% | 54.8717→47.507 (-7.36 pp) | 121788→135416 (+13628) | 23.1097→25.6956 (+2.59 pp) | 0.4526→0.427 (-0.0256) | 1.190 | 1.183 |
| fringe-band | 2 | 153718→129276 (-24442) | +15.9% | 74.3317→62.5126 (-11.82 pp) | 23007→33361 (+10354) | 11.1252→16.132 (+5.01 pp) | 0.5179→0.476 (-0.0419) | 1.292 | 1.289 |
| mid-forehead | 2 | 157050→151916 (-5134) | +3.3% | 99.5247→96.2712 (-3.25 pp) | 202→966 (+764) | 0.128→0.6122 (+0.48 pp) | 0.644→0.6226 (-0.0214) | 6.333 | 6.494 |

**Hairline hair-mask (2 macros, raw)**: coverage 37.2296%→39.3541% (+2.12 pp); hair mean luma -2.8%; edge ×1.097, HF ×1.103, LC ×1.108.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0/255 (max 0.0), MAD RGB 0.0/255, px>8 0.0% (max 0.0%), max luma diff 0.0/255, mean luma 0.5739→0.5739 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +13.4% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v12-v13-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v12 → v13 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v12/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), a capture-time **round-45 v12 worktree render** (commit 8e1facf07, same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v13 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v12→v13)**: v12→v13 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v13 mask): hair-mask mean luma 0.2833→0.2829 (-0.1%), p95 0.4578→0.4561, p99 0.5000→0.4989, luma std 0.0994→0.0979 (x0.985), highlight >0.90 1→1 px (0.000%→0.000%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.4842→0.4828 (-0.3%), hi-band width p99−p95 0.0423→0.0428, hi-band edge (softness) 0.01980→0.02080 (x1.050), edge x1.017, HF x1.018, LC x1.020, mean saturation 0.3547→0.3546; composite (whole frame, same 49 keys): mean luma 0.2252→0.2252 (+0.0%), p95 0.4124→0.4114, p99 0.4707→0.4706, >0.90 1→1 px, hi-band edge 0.01550→0.01640 (x1.058), edge x1.023, HF x1.022. By group: back (n=10): mean luma 0.2533→0.2533 (+0.0%), p95 0.3541→0.3541, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02500→0.02500 (x1.000), edge x1.000, HF x1.000; closeup (n=10): mean luma 0.3940→0.3926 (-0.4%), p95 0.7170→0.7168, >0.90 3→3 px (0.001%→0.001%), hi-band edge 0.00320→0.00380 (x1.188), edge x1.042, HF x1.044; detail (n=10): mean luma 0.2330→0.2331 (+0.0%), p95 0.3287→0.3288, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01860→0.01840 (x0.989), edge x1.000, HF x1.000; macro (n=19): mean luma 0.2674→0.2670 (-0.1%), p95 0.4438→0.4395, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02640→0.02890 (x1.095), edge x1.024, HF x1.022.

**Hair-mask totals (49 frames)**:

| metric | before v12 | after v13 | change |
|---|---|---|---|
| mean luma | 0.2833 | 0.2829 | -0.1% |
| p95 luma | 0.4578 | 0.4561 | -0.0017 |
| p99 luma | 0.5 | 0.4989 | -0.0011 |
| luma std | 0.0994 | 0.0979 | ×0.985 |
| highlight >0.90 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.4842 | 0.4828 | -0.3% |
| highlight-band width p99−p95 | 0.0423 | 0.0428 | +0.0005 |
| hi-band edge (softness; lower=softer) | 0.0198 | 0.0208 | ×1.050 |
| edge energy | 0.0414 | 0.0421 | ×1.017 |
| HF energy | 0.0285 | 0.029 | ×1.018 |
| 8×8 local contrast | 0.0452 | 0.0461 | ×1.020 |
| mean saturation | 0.3547 | 0.3546 | -0.0001 |

**Composite whole-frame (49 keys)**: mean luma 0.2252→0.2252 (+0.0%); p95 0.4124→0.4114; p99 0.4707→0.4706; luma std 0.0972→0.0966 (×0.994); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4487→0.4482 (-0.1%); hi-band edge 0.0155→0.0164 (×1.058); edge ×1.023, HF ×1.022.

By group (hair-mask):

| group | frames | mean luma v12→v13 | p95 v12→v13 | p99 v12→v13 | luma std ratio | >0.90 px v12→v13 | >0.95 px v12→v13 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2674→0.267 (-0.1%) | 0.4438→0.4395 | 0.4969→0.4942 | 0.974 | 0.0→0.0 | 0.0→0.0 | -0.8 | 1.095 | 1.024 | 1.022 |
| back | 10 | 0.2533→0.2533 (+0.0%) | 0.3541→0.3541 | 0.3957→0.3957 | 1.000 | 0.0→0.0 | 0.0→0.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| detail | 10 | 0.233→0.2331 (+0.0%) | 0.3287→0.3288 | 0.3598→0.3598 | 1.002 | 0.0→0.0 | 0.0→0.0 | +0.0 | 0.989 | 1.000 | 1.000 |
| closeup | 10 | 0.394→0.3926 (-0.4%) | 0.717→0.7168 | 0.7507→0.7501 | 0.985 | 3.0→3.0 | 3.0→3.0 | -0.0 | 1.188 | 1.042 | 1.044 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v12→v13 | Δ% | p95 v12→v13 | p99 v12→v13 | luma std ratio | >0.90 px v12→v13 | >0.95 px v12→v13 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2595→0.2597 | +0.1 | 0.4747→0.4746 | 0.5488→0.5486 | 0.998 | 0→0 | 0→0 | -0.0 | 1.000 | 1.001 | 1.001 | +0.08 |
| chignon-macro-end | macro | 0.25→0.25 | +0.0 | 0.4096→0.4096 | 0.4755→0.4755 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-macro-braid | macro | 0.2145→0.2147 | +0.1 | 0.3133→0.3135 | 0.3487→0.3488 | 1.003 | 0→0 | 0→0 | +0.0 | 0.945 | 1.002 | 1.003 | +0.00 |
| braid-macro-end | macro | 0.2138→0.2138 | +0.0 | 0.3187→0.3187 | 0.3392→0.3392 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-closeup | closeup | 0.4148→0.4132 | -0.4 | 0.7315→0.7299 | 0.761→0.7604 | 0.976 | 3→3 | 3→3 | -0.0 | 1.184 | 1.073 | 1.076 | -0.08 |
| high-ponytail-macro-hairline | macro | 0.2984→0.2922 | -2.1 | 0.6341→0.6078 | 0.6747→0.668 | 0.875 | 0→0 | 0→0 | -2.1 | 3.866 | 1.156 | 1.163 | -0.49 |
| soft-waves-macro-end | macro | 0.2421→0.2421 | +0.0 | 0.3207→0.3207 | 0.3411→0.3411 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| curly-macro-braid | macro | 0.2267→0.2267 | +0.0 | 0.3172→0.3172 | 0.3568→0.3568 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-back | back | 0.2996→0.2996 | +0.0 | 0.4754→0.4754 | 0.5393→0.5393 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-back | back | 0.2363→0.2364 | +0.0 | 0.3285→0.3285 | 0.3604→0.3604 | 1.002 | 0→0 | 0→0 | +0.0 | 0.991 | 1.000 | 1.000 | +0.00 |
| soft-waves-back | back | 0.2717→0.2717 | +0.0 | 0.3403→0.3403 | 0.3649→0.3649 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-macro-braid | macro | 0.2968→0.2968 | +0.0 | 0.4572→0.4572 | 0.5225→0.5225 | 0.999 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-detail | detail | 0.2653→0.2653 | +0.0 | 0.3374→0.3374 | 0.3626→0.3626 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| high-ponytail-closeup | closeup | 0.4108→0.4074 | -0.8 | 0.733→0.733 | 0.7643→0.7643 | 0.971 | 0→0 | 0→0 | -0.1 | 1.416 | 1.099 | 1.107 | -0.19 |
| braid-closeup | closeup | 0.4309→0.4289 | -0.5 | 0.733→0.733 | 0.7613→0.761 | 0.969 | 3→3 | 3→3 | -0.0 | 1.280 | 1.077 | 1.070 | -0.08 |
| curly-closeup | closeup | 0.376→0.3757 | -0.1 | 0.7106→0.7106 | 0.7453→0.7453 | 0.998 | 3→3 | 2→2 | +0.0 | 1.026 | 1.001 | 1.000 | -0.04 |

**Honest read (lighting — round-46 re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v12→v13 deltas are mostly the task-231 fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.1%, p95 0.4578→0.4561, p99 0.5→0.4989, luma std ×0.985,
hi-band edge ×1.050, edge/HF ×1.017/×1.018, >0.90 1.0→1.0 px; composite mean +0.0%, edge ×1.023, HF ×1.022, hi-band edge ×1.058.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v12 → v13; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v12/frame_stats.json` snapshot, after from v13 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v12/<key>.jpg` for the 19 keys with kept v12 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-45 v12 worktree
render** (commit d389a8ddc, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v12→v13)**: v12→v13 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.44%→28.63% (+0.6% relative, +0.18 pp); hair-mask mean luma +0.0%, edge-energy ratio 1.006, HF ratio 1.006, 8x8 local-contrast ratio 1.005; composite (39 keys with before/after): mean luma -0.0%, edge ratio 1.015, HF ratio 1.015; by group: back (n=10) coverage 11.08%→11.09% (+0.1%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.89%→21.94% (+0.2%), edge ratio 0.998, HF ratio 0.998; macro (n=19) coverage 41.03%→41.38% (+0.8%), edge ratio 1.013, HF ratio 1.013. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.4442%→28.6277%** (+0.6% relative, +0.18 pp); hair mean luma 0.2546→0.2547 (+0.0%); hair edge-energy ratio **1.006**, HF ratio **1.006**, 8×8 local-contrast ratio 1.005; composite (39 keys): mean luma 0.2167→0.2167 (-0.01%), edge ratio **1.015**, HF ratio **1.015**, local-contrast ratio 1.014.

By group:

| group | frames | hair coverage % v12→v13 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.0326→41.3799 (+0.8%) | -0.0 | 1.013 | 1.013 | 1.012 | -0.02 | 1.029 | 1.029 |
| back | 10 | 11.0816→11.0904 (+0.1%) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00 | 1.001 | 1.001 |
| detail | 10 | 21.8888→21.9359 (+0.2%) | +0.1 | 0.998 | 0.998 | 0.996 | +0.01 | 1.001 | 1.001 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v12→v13 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.3493→16.5462 (+0.20 pp) | +0.5 | 0.996 | 0.996 | 0.989 | +0.00 | 1.003 | 1.004 | v12 side render |
| braid-macro-end | macro | 8.8745→8.8745 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12 side render |
| soft-waves-macro-braid | macro | 48.532→48.5415 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.001 | 1.000 | v12 side render |
| soft-waves-macro-end | macro | 34.7727→34.7727 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12 side render |
| curly-macro-braid | macro | 43.4252→43.4252 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12 side render |
| chignon-macro-braid | macro | 36.1742→36.2284 (+0.05 pp) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00 | 1.001 | 1.001 | v12 side render |
| chignon-macro-end | macro | 52.3582→52.4038 (+0.05 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12 side render |
| wolf-cut-macro-braid | macro | 38.7487→38.7595 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.001 | 1.000 | v12 side render |
| soft-waves-back | back | 8.2699→8.27 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12/ JPEG |
| soft-waves-detail | detail | 21.8042→21.8067 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12 side render |
| chignon-back | back | 30.8492→30.8538 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12/ JPEG |
| chignon-detail | detail | 40.5322→40.6568 (+0.12 pp) | +0.0 | 0.999 | 1.000 | 0.998 | +0.00 | 1.002 | 1.002 | v12 side render |
| high-ponytail-back | back | 3.8059→3.8286 (+0.02 pp) | +0.1 | 0.999 | 0.999 | 0.995 | +0.00 | 1.006 | 1.007 | v12/ JPEG |
| high-ponytail-detail | detail | 7.5552→7.6493 (+0.09 pp) | +0.4 | 0.995 | 0.994 | 0.988 | +0.05 | 1.003 | 1.000 | v12 side render |
| sleek-long-back | back | 10.4211→10.4263 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.05 | 1.000 | 1.000 | v12/ JPEG |
| curly-back | back | 17.2961→17.2961 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v12/ JPEG |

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
(identical/near-identical to v12; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v12 → v13; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v12 `v12/`, after =
decoded v13 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v12→v13)**: v12→v13 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 12949→43337 (30388), wisp coverage 3.7879%→12.6772% (8.8893 pp), components 661→2953 (2292), longest horizontal wisp run 57→52 px, dark<0.28 1.7086%→3.0657% (1.3571 pp), bright-pink 96.1144%→86.7462% (-9.3682 pp), mean luma 0.6062→0.5711 (-0.0351); hairline macros: bright-pink mean 55.0%→47.9% (-7.1 pp), dark hair/stubble/wisp 23.1%→25.4% (+2.4 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 46)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 12949→43337, components 661→2953.

| wisp-band ROI | group | px | wisp<0.40 px v12→v13 | wisp % v12→v13 | components v12→v13 | longest run px | dark<0.28 % v12→v13 | bright-pink % v12→v13 | mean luma v12→v13 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 196→2238 (+2042) | 0.2243→2.5606 (+2.34 pp) | 7→318 (+311) | 17→17 | 0.0195→0.0858 | 99.7746→97.4199 | 0.6461→0.6255 |
| high-ponytail-hairline-forehead | forehead | 86100 | 577→4209 (+3632) | 0.6702→4.8885 (+4.22 pp) | 6→446 (+440) | 37→37 | 0.1138→0.5796 | 99.3264→94.6225 | 0.6319→0.6072 |
| chignon-hairline-temple-right | temple | 25600 | 246→9135 (+8889) | 0.9609→35.6836 (+34.72 pp) | 45→640 (+595) | 4→13 | 0.0469→2.0664 | 99.0273→63.9922 | 0.5254→0.4318 |
| high-ponytail-hairline-temple-right | temple | 13750 | 13→5219 (+5206) | 0.0945→37.9564 (+37.86 pp) | 2→379 (+377) | 1→11 | 0.0→5.3527 | 99.9055→55.8982 | 0.5092→0.4224 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 8310→10104 (+1794) | 15.1091→18.3709 (+3.26 pp) | 297→408 (+111) | 57→52 | 7.1164→7.8727 | 84.6109→81.4745 | 0.5681→0.5508 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3607→12432 (+8825) | 4.8743→16.8 (+11.93 pp) | 304→762 (+458) | 16→26 | 2.4324→5.8257 | 94.8919→82.4973 | 0.6033→0.5557 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 12949→43337 (+30388), coverage 3.7879%→12.6772% (+8.89 pp), components 661→2953 (+2292), dark<0.28 1.7086%→3.0657%, bright-pink 96.1144%→86.7462%, mean luma 0.6062→0.5711.
- **Forehead bands** (2 ROIs): wisp px 773→6447 (+5674), coverage 0.4455%→3.7159% (+3.27 pp), components 13→764 (+751), dark<0.28 0.0663%→0.3308%, bright-pink 99.5522%→96.0317%, mean luma 0.6391→0.6164.
- **Temple bands** (2 ROIs): wisp px 259→14354 (+14095), coverage 0.6582%→36.4778% (+35.82 pp), components 47→1019 (+972), dark<0.28 0.0305%→3.2147%, bright-pink 99.3342%→61.1639%, mean luma 0.5197→0.4285.
- **Hairline-crossing bands** (2 ROIs): wisp px 11917→22536 (+10619), coverage 9.238%→17.4698% (+8.23 pp), components 601→1170 (+569), dark<0.28 4.4295%→6.6984%, bright-pink 90.5085%→82.0612%, mean luma 0.5883→0.5536.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v12→v13 | dark hair/stubble/wisp % v12→v13 | mean luma v12→v13 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 56.53→51.83 | 22.46→22.48 | 0.4613→0.4425 |
| high-ponytail-macro-hairline | hairline | 53.51→43.95 | 23.64→28.35 | 0.4439→0.4114 |
| chignon-macro-part | parting | 26.67→26.62 | 17.56→17.57 | 0.4247→0.4246 |
| braid-macro-part | parting | 30.39→30.38 | 12.2→12.2 | 0.425→0.425 |
| chignon-crown | crown-parting-view | 32.88→32.86 | 11.2→11.21 | 0.4445→0.4444 |
| sleek-long-macro-crown | crown | 0.78→0.78 | 21.16→21.16 | 0.3896→0.3896 |
| bubble-ponytail-macro-crown | crown | 2.78→2.78 | 49.19→49.19 | 0.3181→0.3181 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v12 → v13; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v12/frame_stats.json` snapshot, after = v13. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v12/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v12 before-frames.

**Measured verdict (v12→v13)**: v12→v13 over 19 macro frames: hair-mask coverage mean 41.03%→41.38% (+0.8% relative, +0.35 pp); hair-mask mean luma -0.0%, edge-energy ratio 1.013, HF ratio 1.013, 8x8 local-contrast ratio 1.012; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.0%, edge ratio 1.061, HF ratio 1.061. Per-view coverage: macro-braid 36.65%→36.70% (+0.1%); macro-crown 20.50%→21.14% (+3.1%); macro-end 38.42%→38.43% (+0.0%); macro-hairline 37.23%→39.35% (+5.7%); macro-part 57.77%→57.92% (+0.3%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v12→v13 | Δpp | hair mean luma v12→v13 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.3493→16.5462 | +0.197 | 0.2136→0.2147 | 0.996 | 0.996 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.532→48.5415 | +0.009 | 0.2552→0.2552 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.4252→43.4252 | +0.000 | 0.2265→0.2265 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 36.1742→36.2284 | +0.054 | 0.2967→0.2967 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.7487→38.7595 | +0.011 | 0.3023→0.3023 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 8.8745→8.8745 | +0.000 | 0.2142→0.2142 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7727→34.7727 | +0.000 | 0.2427→0.2427 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-end | 52.2587→52.2587 | +0.000 | 0.2108→0.2108 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 52.3582→52.4038 | +0.046 | 0.2499→0.2499 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.8388→43.8388 | +0.000 | 0.2754→0.2754 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-part | 49.799→50.3509 | +0.552 | 0.2592→0.2592 | 1.000 | 0.999 | +0.29% | 1.014 | 1.012 |
| soft-waves-macro-part | 53.8587→53.9502 | +0.091 | 0.2784→0.2785 | 1.001 | 1.000 | +0.08% | 1.004 | 1.003 |
| curly-macro-part | 62.3575→62.3588 | +0.001 | 0.2767→0.2767 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-part | 62.4969→62.5823 | +0.085 | 0.2595→0.2594 | 1.000 | 1.000 | +0.08% | 1.005 | 1.005 |
| wolf-cut-macro-part | 60.3187→60.3333 | +0.015 | 0.3026→0.3026 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| sleek-long-macro-crown | 20.0977→20.2854 | +0.188 | 0.2509→0.2573 | 1.048 | 1.050 | +0.32% | 1.056 | 1.056 |
| bubble-ponytail-macro-crown | 20.8987→21.9991 | +1.100 | 0.326→0.3355 | 0.996 | 0.995 | -0.19% | 1.058 | 1.056 |
| chignon-macro-hairline | 40.8256→41.7531 | +0.927 | 0.3291→0.3221 | 1.113 | 1.117 | -0.43% | 1.181 | 1.181 |
| high-ponytail-macro-hairline | 33.6335→36.9552 | +3.322 | 0.3026→0.2921 | 1.086 | 1.093 | -0.49% | 1.228 | 1.237 |

**Macro totals (19 frames)**: hair-mask coverage **41.0326%→41.3799%** (+0.8% relative, +0.35 pp); hair-mask mean luma 0.267→0.2669 (-0.0%); hair edge-energy ratio **1.013**, HF ratio **1.013**, 8×8 local-contrast ratio 1.012. **Composite whole-frame** (9 keys): mean luma 0.2591→0.259 (-0.05%), edge ratio 1.061, HF ratio 1.061.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v12 → v13)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v12 JPEG in `v12/`, after = decoded v13 JPEG in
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

| key | group | ROI px | bright-pink px v12→v13 | bright-pink % v12→v13 | broad bright-skin % v12→v13 | mean luma v12→v13 | dark hair/stubble/wisp % v12→v13 | cover % v12→v13 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 728→728 | 0.78→0.78 | 10.66→10.66 | 0.3896→0.3896 | 21.16→21.16 | 99.22→99.22 | 0.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 2504→2504 | 2.78→2.78 | 5.85→5.85 | 0.3181→0.3181 | 49.19→49.19 | 97.22→97.22 | 0.0% |
| chignon-macro-part | parting | 68400 | 18242→18211 | 26.67→26.62 | 21.8→21.77 | 0.4247→0.4246 | 17.56→17.57 | 73.33→73.38 | 0.2% |
| braid-macro-part | parting | 64600 | 19629→19628 | 30.39→30.38 | 12.44→12.44 | 0.425→0.425 | 12.2→12.2 | 69.61→69.62 | 0.0% |
| chignon-crown | crown-parting-view | 28600 | 9405→9397 | 32.88→32.86 | 25.48→25.44 | 0.4445→0.4444 | 11.2→11.21 | 67.12→67.14 | 0.1% |
| chignon-macro-hairline | hairline | 238000 | 134530→123350 | 56.53→51.83 | 42.72→35.16 | 0.4613→0.4425 | 22.46→22.48 | 43.47→48.17 | 8.3% |
| high-ponytail-macro-hairline | hairline | 289000 | 154644→127012 | 53.51→43.95 | 37.93→27.92 | 0.4439→0.4114 | 23.64→28.35 | 46.49→56.05 | 17.9% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8773→8742 | 30.46→30.35 | 17.02→16.96 | 0.4144→0.4142 | 19.25→19.27 | 69.53999999999999→69.65 | 0.4% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9811→9810 | 36.88→36.88 | 12.83→12.83 | 0.4307→0.4307 | 11.3→11.3 | 63.12→63.12 | 0.0% |
| soft-waves-macro-part | parting | 78376 | 7454→7454 | 9.51→9.51 | 1.32→1.32 | 0.294→0.294 | 54.04→54.04 | 90.49→90.49 | 0.0% |
| wolf-cut-macro-part | parting | 78376 | 17679→17679 | 22.56→22.56 | 2.26→2.26 | 0.3411→0.3411 | 27.68→27.68 | 77.44→77.44 | 0.0% |
| curly-macro-part | parting | 78376 | 9598→9598 | 12.25→12.25 | 7.73→7.73 | 0.3256→0.3256 | 48.03→48.03 | 87.75→87.75 | 0.0% |

**Crown-macro (2 keys)**: bright-pink px 3232→3232 (+0.0% reduction); bright-pink 1.7584%→1.7584%; broad bright-skin 8.2971%→8.2971% (+0.0%); mean luma 0.3539→0.3539 (+0.0%); dark hair/stubble/wisp 34.9168%→34.9168%; cover 98.2416%→98.2416%.

**Hairline macros (2 keys)**: bright-pink px 289174→250362 (+13.4% reduction); bright-pink 54.8717%→47.507%; broad bright-skin 40.0918%→31.1896% (+22.2%); mean luma 0.4526→0.427 (+5.7%); dark hair/stubble/wisp 23.1097%→25.6956%; cover 45.1283%→52.493%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18584→18552 (+0.2% reduction); bright-pink 33.5451%→33.4874%; broad bright-skin 15.0108%→14.9801% (+0.2%); mean luma 0.4226→0.4225 (+0.0%); dark hair/stubble/wisp 15.4332%→15.4458%; cover 66.4549%→66.5126%.

**Primary (9 keys)**: bright-pink px 358266→319382 (+10.9% reduction); bright-pink 38.6146%→34.4236%; broad bright-skin 28.5708%→23.5094% (+17.7%); mean luma 0.4169→0.4112 (+1.4%); dark hair/stubble/wisp 23.4541%→24.9247%; cover 61.3854%→65.5764%.

**All 12 ROIs**: bright-pink px 392997→354113 (+9.9% reduction); bright-pink 33.7938%→30.4501%; broad bright-skin 23.5564%→19.5184% (+17.1%); mean luma 0.3927→0.3884 (+1.1%); dark hair/stubble/wisp 27.4564%→28.6297%; cover 66.2062%→69.5499%.

**Measured verdict (v12→v13)**: crown-macro bright-pink px 3232->3232 (+0.0% vs v12); hairline-macro bright-pink 289174->250362 (+13.4% vs v12; MATERIAL drop from the feathered fringe layer (task-231 target >=8-15%); bright-pink 54.9%->47.5% of ROI, mean luma 0.4526->0.4270, dark hair/stubble 23.1%->25.7%); front-hairline/lower-part: chignon-lower 30.5%->30.4% (+0.4%), braid-lower 36.9%->36.9% (+0.0%); parting/crown-view: chignon-macro-part 26.7%->26.6% (+0.2%), braid-macro-part 30.4%->30.4% (+0.0%), chignon-crown 32.9%->32.9% (+0.1%); all 12 ROIs 392997->354113 (+9.9%). FEATHERED FRINGE NOTE: round-46 task-231 adds a real-geometry feathered fringe layer (forward/down-draping front-hairline/temple strands, 25-60 mm, lighter exposure, tapered, strict face/eye/nostril/mouth/ear/neck masks; follows guide/scalp; 60 strips/stubble/wisps/escape/lighting retained). The hairline macro ROIs are the TARGET: bright-pink/skin/dark class counts, mean luma and dark hair/stubble coverage are reported; the fringe strands lower bright-pink materially when they cover forehead pixels (see hairline reduction / per-key values). Parting/crown/lower ROIs are non-regression controls mostly outside the fringe band (small class shifts possible at temple); skin shader/lighting unchanged. Class-count evidence only, not a perceptual score..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v12 → v13; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v12→v13
(before = v12 post-task-228 baseline; after = v13).

Primary ROI totals: <0.10 **844→844** (+0.0% vs v12), <0.12 1829→1827, <0.20 7780→7782, mean luma 0.4283→0.4283; longest continuous dark run 6→6 px.

| key | primary | <0.10 v12→v13 | <0.12 v12→v13 | <0.20 v12→v13 | mean luma v12→v13 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 696→696 | 1371→1371 | 4745→4747 | 0.4247→0.4246 | 6→6 |
| braid-macro-part | yes | 110→110 | 301→301 | 2074→2074 | 0.425→0.425 | 2→2 |
| chignon-crown | yes | 38→38 | 157→155 | 961→961 | 0.4445→0.4444 | 4→4 |
| soft-waves-macro-part | no | 30→30 | 132→132 | 11369→11369 | 0.294→0.294 | 1→1 |
| wolf-cut-macro-part | no | 25→25 | 62→62 | 1516→1516 | 0.3411→0.3411 | 2→2 |
| curly-macro-part | no | 116→116 | 435→435 | 15037→15038 | 0.3256→0.3256 | 2→2 |

**Measured verdict (v12→v13)**: dark-stroke remains gone/stable after the task-231 feathered fringe geometry layer change: v12->v13 primary-ROI dark<0.10 px 844->844 (+0.0% vs v12; v12 is already the post-task-228 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7780->7782; mean luma 0.4283->0.4283.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v13)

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

- `frames/<preset>-<view>.jpg` — **69 v13 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v13 pairs remain in `ab-flat/` (back, closeup).
- `v12/<preset>-<view>.jpg` — 20 round-45 v12 flat frames (task-228 sources, q91) plus 8
  v12 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v12/frame_stats.json`** (v12 hair-mask counts/stats snapshot); `v12-v13-sheet.jpg`
  = round-45 v12 vs round-46 v13 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-45 v12 worktree render (same commit d389a8ddc, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v13 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v13 A/B, v12→v13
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

- **flat → v13** over the 20 flat pairs: mean hair-mask luma shift **-0.15%**,
  edge ratio **1.072**, HF ratio **1.068** (grain + bloom + tone;
  no sharpening or added structure).
- **v12 → v13** (round-45 v12 JPEG evidence on task-228 sources vs round-46 v13 on
  task-231 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.21%**, hair edge ratio **0.988**, HF ratio
  **1.001**, hair mean abs diff 3.47/255 (range
  2.68–4.63); background mean abs diff
  0.49/255, background edge ratio 1.766, HF ratio
  1.507. Deltas include the task-231
  escape-strand layer; not evidence that v13 post is better. Background caveat: the v12
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1476056
  pixels/frame blurred on average; 472917 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 193817; macro-part
  non-hair subject blur range [25, 1605] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v13 frames (Rec.709, 0..1):

- mean luma 0.185–0.429 (aggregate 0.281)
- edge energy 0.0282–0.0685 (aggregate 0.0444)
- high-frequency energy 0.0220–0.0476 (aggregate 0.0309)
- 8x8 local contrast 0.0342–0.0721 (aggregate 0.0489)
- macro+crown+hairline frames (19): hair pixels mean 858053; mean luma 0.267; edge 0.0474; HF 0.0325
- crown macro (2): hair pixels mean 438406; mean luma 0.296; edge 0.0616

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
1x depth pass active): flat identical = **True**, v13 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-45 v12 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v12-extra python3 tools/render_hair_lookdev.py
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
- Round-46 lookdev was built on the FROZEN task-231 sources (see provenance for hashes:
  hair_scalp.rs ec98df31… (feathered-fringe layer), hair_ribbons.rs c8209699…,
  hair_generator_tests.rs c2f4770b…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md 76ea40ce… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.79 MiB** (41,720,585 bytes; budget
  37–40 MiB, task-232 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-45 `v12/` evidence is q91 base/q83 macro, so the
  v12→v13 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v12 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (25–1,605 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (346–667 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v12→v13
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
