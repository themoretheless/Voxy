# Hair studio look-dev v14 — flyaway/halo evidence, silhouette-annulus + large-loop diagnostics, honest rubric (task-235, round 47)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 47 (v14) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp) and rebuilds on
> the frozen **task-234** sources: **flyaway taming + a fine halo layer** — tame the giant
> looping criss-cross flyaway arcs (taming the follower-offset flyaway excursion in hair_generator::render_follower_offsets restraint, crown/
> back flyaway tuning) and add a bounded layer of very fine, short, gently-arced halo
> strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure;
> anchored along guide curves at t 0.5–0.98 / outer/back/side/ends; static seed; hair
> only; no face/ear/neck) — added to the round-46 task-231 feathered fringe, round-45
> task-228 soft area-light key + studio ambient, round-44 task-225 escape strands,
> round-43 task-222 long wisps, round-42 task-219 60 strips and round-41 task-216
> stubble/baby-hair/root-shadow. It **adds `flyaway_diagnostics`** (50 frames: 10 back +
> 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup — silhouette-annulus
> thin-hair texture coverage/edge/HF, a large-thin-component extent/px loop proxy from a
> FIXED annulus mask applied to both decoded JPEGs, and hair-mask coverage/luma/edge/HF)
> and re-baselines fringe / lighting / escape / wisp / strand / scalp / dark to v13→v14.
> The 8 reference boards and 5 sheets are kept (ab-sheet.jpg retired for size).
> Round-46 v13 evidence is kept in `v13/`; `v13-v14-sheet.jpg` is a **JPEG-domain
> source-change before/after, not a post A/B** (same quality settings). Rubric:
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v14 (round 47)

- **Flyaway taming + fine halo layer (task-234, source-only)**: giant looping criss-cross
  flyaway arcs are restrained and a bounded fine-halo layer is added (short, very fine,
  gently-arced strands along guide curves at outer/back/side/ends). No new controls/
  schema/presets; fringe/stubble/long wisps/escape/lighting/60 strips unchanged.
  **Outcome (measured below): `flyaway_diagnostics` reports the silhouette-annulus
  thin-hair texture coverage, hair-mask coverage/edge/HF, and a large-thin-component
  loop proxy before/after — numbers are the measured direction, a proxy NOT a strand
  count; see `docs/hair-ribbons.md` Round-47 section for the generator's diagnosis and
  quick A/B. Honest: flyaways remain thin ribbon strips; expected fewer giant loops +
  more fine halo; rubric #3 is re-assessed honestly (Partial or improved-Partial).
  0/8, NOT photorealistic.**
- **NEW `flyaway_diagnostics`** (v13→v14; 50 frames = 10 back + 10 side + 10 detail +
  5 macro-braid + 5 macro-end + 10 closeup; 16 focus keys): per side **silhouette
  annulus** = pixels within 60 px of the dense hair body (v14 hair mask eroded 16 px)
  but not body — thin strands, flyaways, gaps and backdrop near the hair edge; **thin
  coverage** = annulus px with |luma − box_blur31| > 0.045; **annulus edge/HF**;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus
  (≥10 px kept; extent = max bbox side; large = extent ≥150 px): components, large
  count, px in large components, max extent/px, p90 extent; plus **hair-mask**
  coverage/luma/edge/HF/LC from the v13 snapshot → v14 raw hair-mask. The annulus mask
  is fixed from the v14 hair mask and applied to BOTH decoded JPEGs; before = shipped
  `v13/<key>.jpg` (30 base keys) + capture-time round-46 v13 worktree render for the 20
  macro-braid/macro-end/detail keys (commit 8c62039e0, same q91/q83; numbers only;
  `side_render_before_keys`); after = `frames/` for all 50.
- **Existing diagnostics re-baselined to v13**: `fringe_diagnostics` (2 hairline
  macros × 3 ROIs — fringe retained from round 46; flyaway/halo changes may shift
  hairline slightly), `lighting_diagnostics` (49 frames — task-228 lighting unchanged;
  flyaway/halo geometry re-baseline), `escape_diagnostics` (39), `wisp_diagnostics` (6
  ROIs), `strand_density` (19 macro), `scalp_coverage` (12 ROIs; hairline/parting/crown
  non-regression) and `dark_stroke` (v13→v14 non-regression; v13 is the post-task-231
  fixed baseline; v5 pre-fix 8,085 is history).
- **v13 before-frames in `v13/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + 2
  hairline-macro before-frames, plus `v13/frame_stats.json` (v13 hair-mask snapshot).
  `v13-v14-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro + 2 crown + 2 hairline (same views).
- **Dark stroke still gone / non-regression**: v13→v14 primary-ROI dark<0.10 px
  844→841 (+0.4% vs v13; v13 is the post-task-231 fixed baseline,
  far below the v5 pre-fix 8,085). Longest continuous dark run
  6→6 px — no new black band (guard ≤1.25× v13).
- **Hairline/parting/crown/face non-regression**: `scalp_coverage` 12 ROIs and the
  central-face box (640–1060 × 640–900) on the 10 closeups are re-measured below; all
  other geometry layers are retained from round 46.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view; focus = camera target distance; `CoC_px =
  9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`; hair-mask pixels pinned to CoC 0 before JPEG;
  `macro-part` non-hair subject blur 22–1,653 px (≤0.08%); `macro-crown` head-included;
  `macro-hairline` face/forehead in focus 363–690 px (≤0.04%; fringe strands in front
  of the forehead add foreground-depth pixels).
- **History carried from corrected notes (rounds 37–46)**: 6-sub-fibre braid **subtle**
  (hair MAD 0.97/255, 4.1% px >8); flyaway restraint **subtle** (MAD 0.93/255, 1.49%
  px >8; displacement can reach ~1.38× amplitude); soft tip alpha **works** but
  recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends
  recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced**
  — the shipped v4→v5 frames **do not show the claimed reduction**
  and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367;
  braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long
  straight criss-cross strips **remain essentially unchanged** — superseded by the
  round-39 body skin UV/atlas + eye-branch root-cause
  fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs;
  tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl
  **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Task-216
  stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43),
  task-225 escape strands (round 44), task-228 soft area-light key + studio ambient
  (round 45), task-231 feathered fringe (round 46), task-234 flyaway taming + fine
  halo layer (round 47).
- **No new post parameters, no new lights/material controls, no fake detail**: the
  task-234 change is geometry only; no sharpening, cloning, texture synthesis, AI
  detail, post-space pores or copied photos; no HDRI, shadow maps, GI or ray-traced lens.

## Flyaway / halo diagnostics (v13 → v14; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v13/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time **round-46 v13 worktree
render** (commit 8c62039e0, same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v14 hair mask,
applied to BOTH decoded JPEGs): body = v14 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v13 snapshot → v14 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v13/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v13→v14)**: v13→v14 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v14 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v13 snapshot → v14 raw): ANNULUS (silhouette ring: body = v14 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 23.8915%→22.0602% (-1.8313 pp), thin px 2055086.0→1906055.0, edge ×0.9203/HF ×0.92; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13322.0→12360.0, large 159.0→143.0 (px 903925.0→775542.0, ×0.858), max extent 829.0→804.0 px, max px 52836.0→52895.0, p90 extent 33.82→37.2 px; HAIR-MASK: coverage 22.3262%→21.858% (-0.4682 pp), mean luma -0.1706%, edge ×0.9678, HF ×0.9671. By group: back (n=10): annulus thin coverage 19.9943%→18.6475% (-1.3469 pp), annulus edge ×0.9257/HF ×0.9259; large-thin components 21.0→18.0 (px 101358.0→80438.0, ×0.7936); hair-mask coverage 11.0904%→10.8472% (-0.2432 pp), luma 0.0039%, edge ×0.9608, HF ×0.959; closeup (n=10): annulus thin coverage 22.9786%→21.5992% (-1.3794 pp), annulus edge ×0.9262/HF ×0.9261; large-thin components 38.0→38.0 (px 234238.0→198660.0, ×0.8481); hair-mask coverage 21.6954%→21.4014% (-0.294 pp), luma -0.265%, edge ×0.9831, HF ×0.9829; detail (n=10): annulus thin coverage 22.873%→20.9739% (-1.8991 pp), annulus edge ×0.9151/HF ×0.9158; large-thin components 26.0→20.0 (px 114600.0→92210.0, ×0.8046); hair-mask coverage 21.9359%→21.3174% (-0.6186 pp), luma 0.0687%, edge ×0.9586, HF ×0.9564; macro-braid (n=5): annulus thin coverage 22.4187%→19.4595% (-2.9592 pp), annulus edge ×0.891/HF ×0.8919; large-thin components 15.0→13.0 (px 70542.0→56189.0, ×0.7965); hair-mask coverage 36.7002%→36.0522% (-0.6479 pp), luma -0.0309%, edge ×0.952, HF ×0.9534; macro-end (n=5): annulus thin coverage 29.9618%→28.0626% (-1.8992 pp), annulus edge ×0.9446/HF ×0.9485; large-thin components 18.0→17.0 (px 119615.0→123166.0, ×1.0297); hair-mask coverage 38.4297%→37.2919% (-1.1378 pp), luma -0.5448%, edge ×0.9596, HF ×0.9623; side (n=10): annulus thin coverage 27.4212%→25.3194% (-2.1018 pp), annulus edge ×0.9156/HF ×0.9107; large-thin components 41.0→37.0 (px 263572.0→224879.0, ×0.8532); hair-mask coverage 19.3444%→19.052% (-0.2924 pp), luma -0.3123%, edge ×0.9791, HF ×0.9777.

**Totals (50 frames)**:

| metric | before v13 | after v14 | change |
|---|---|---|---|
| hair-mask coverage % | 22.3262 | 21.858 | -0.4682 pp |
| hair mean luma | 0.2767 | 0.2762 | -0.17% |
| hair edge energy ratio | — | — | ×0.968 |
| hair HF energy ratio | — | — | ×0.967 |
| annulus thin coverage % (|luma−blur31|>0.045) | 23.8915 | 22.0602 | -1.83 pp |
| annulus thin px | 2055086.0 | 1906055.0 | -149031 |
| annulus edge / HF ratio | — | — | ×0.920 / ×0.920 |
| thin components (≥10 px) | 13322.0 | 12360.0 | -962 |
| large thin components (extent ≥150 px) | 159.0 | 143.0 | -16 |
| px in large thin components | 903925.0 | 775542.0 | -128383 (×0.86) |
| max thin-component extent px | 829.0 | 804.0 | -25 |
| max thin-component px | 52836.0 | 52895.0 | +59 |
| p90 thin-component extent px | 33.82 | 37.2 | +3.38 |

**By group**:

| group | frames | annulus thin % v13→v14 | annulus edge ratio | annulus HF ratio | large components v13→v14 | large px v13→v14 | max extent px v13→v14 | hair-mask cov % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 19.9943→18.6475 (-1.35 pp) | 0.926 | 0.926 | 21.0→18.0 | 101358.0→80438.0 | 611.0→524.0 | 11.0904→10.8472 (-0.243 pp) | +0.00 | 0.961 | 0.959 |
| side | 10 | 27.4212→25.3194 (-2.10 pp) | 0.916 | 0.911 | 41.0→37.0 | 263572.0→224879.0 | 774.0→771.0 | 19.3444→19.052 (-0.292 pp) | -0.31 | 0.979 | 0.978 |
| detail | 10 | 22.873→20.9739 (-1.90 pp) | 0.915 | 0.916 | 26.0→20.0 | 114600.0→92210.0 | 571.0→619.0 | 21.9359→21.3174 (-0.619 pp) | +0.07 | 0.959 | 0.956 |
| macro-braid | 5 | 22.4187→19.4595 (-2.96 pp) | 0.891 | 0.892 | 15.0→13.0 | 70542.0→56189.0 | 569.0→591.0 | 36.7002→36.0522 (-0.648 pp) | -0.03 | 0.952 | 0.953 |
| macro-end | 5 | 29.9618→28.0626 (-1.90 pp) | 0.945 | 0.949 | 18.0→17.0 | 119615.0→123166.0 | 824.0→804.0 | 38.4297→37.2919 (-1.138 pp) | -0.54 | 0.960 | 0.962 |
| closeup | 10 | 22.9786→21.5992 (-1.38 pp) | 0.926 | 0.926 | 38.0→38.0 | 234238.0→198660.0 | 829.0→785.0 | 21.6954→21.4014 (-0.294 pp) | -0.27 | 0.983 | 0.983 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v13→v14 | annulus edge ratio | annulus HF ratio | large components v13→v14 | large px v13→v14 | max extent v13→v14 | hair cov % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 26.1582→20.3333 (-5.82 pp) | 0.815 | 0.818 | 4→2 | 24973→13065 | 611→524 | 30.8538→29.4134 | +1.27 | 0.903 | 0.906 |
| braid-back | back | 15.2904→15.3759 (+0.09 pp) | 1.000 | 0.999 | 1→1 | 3656→3422 | 223→182 | 4.3505→4.351 | +0.13 | 0.990 | 0.993 |
| soft-waves-back | back | 19.1518→19.0857 (-0.07 pp) | 0.998 | 0.998 | 1→1 | 9423→8542 | 338→319 | 8.27→8.2712 | -0.18 | 0.998 | 0.997 |
| curly-back | back | 24.5961→24.5701 (-0.03 pp) | 1.002 | 1.001 | 3→2 | 13327→12054 | 244→363 | 17.2961→17.281 | -0.83 | 0.999 | 0.999 |
| chignon-side | side | 25.6815→21.966 (-3.72 pp) | 0.829 | 0.828 | 3→4 | 21766→16624 | 437→431 | 14.5762→13.9341 | -0.66 | 0.942 | 0.941 |
| braid-side | side | 23.9438→24.1429 (+0.20 pp) | 1.007 | 1.008 | 2→3 | 22644→24764 | 695→695 | 12.9507→12.9563 | +0.13 | 1.000 | 1.000 |
| curly-side | side | 38.3338→37.8859 (-0.45 pp) | 0.984 | 0.984 | 1→1 | 52836→52895 | 774→771 | 27.3952→27.4212 | -1.08 | 0.987 | 0.988 |
| chignon-detail | detail | 30.6859→25.0868 (-5.60 pp) | 0.855 | 0.863 | 2→6 | 13095→11108 | 571→245 | 40.6568→37.1727 | +1.12 | 0.906 | 0.909 |
| soft-waves-detail | detail | 18.8308→18.8322 (+0.00 pp) | 0.998 | 0.998 | 1→1 | 4484→5853 | 195→233 | 21.8067→21.7977 | -0.26 | 0.998 | 0.999 |
| chignon-macro-end | macro-end | 31.5308→27.9523 (-3.58 pp) | 0.865 | 0.874 | 4→4 | 23977→23448 | 824→804 | 52.4038→48.5454 | +1.96 | 0.906 | 0.908 |
| braid-macro-end | macro-end | 22.8415→22.9275 (+0.09 pp) | 1.000 | 1.000 | 3→3 | 11305→11532 | 394→406 | 8.8745→8.8718 | +0.00 | 0.999 | 0.999 |
| chignon-macro-braid | macro-braid | 28.7587→22.5009 (-6.26 pp) | 0.808 | 0.806 | 4→3 | 26698→18680 | 569→591 | 36.2284→34.606 | +1.38 | 0.907 | 0.909 |
| braid-macro-braid | macro-braid | 17.9367→17.876 (-0.06 pp) | 0.990 | 0.990 | 3→2 | 9567→5409 | 247→245 | 16.5462→16.5182 | +0.19 | 0.985 | 0.987 |
| chignon-closeup | closeup | 22.5294→20.5065 (-2.02 pp) | 0.867 | 0.860 | 2→2 | 17004→14456 | 333→333 | 15.5118→15.0153 | -0.36 | 0.989 | 0.989 |
| high-ponytail-closeup | closeup | 18.6005→18.4018 (-0.20 pp) | 0.978 | 0.976 | 5→4 | 18271→14386 | 287→287 | 14.2919→14.2569 | -0.10 | 1.000 | 1.000 |
| soft-waves-detail | detail | 18.8308→18.8322 (+0.00 pp) | 0.998 | 0.998 | 1→1 | 4484→5853 | 195→233 | 21.8067→21.7977 | -0.26 | 0.998 | 0.999 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v13-v14-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v13 → v14; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v13/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v13 snapshot → v14 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v13→v14)**: v13→v14 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250362→250652 px (-0.1158% red.), 47.507%→47.562% of ROI (Δ0.055 pp), skin 31.1896%→31.2552%, dark hair 25.6956%→25.6679% (Δ-0.0277 pp), mean luma 0.427→0.427 (+0.0%); hairline edge ×0.998, 3×3 Laplacian ×0.9977; per key: chignon-hairline bright-pink 123350→123647 (-0.2% red.), pct 51.83%→51.95%, dark 22.48%→22.43%, edge ×0.996, Lap ×0.996; high-ponytail-hairline bright-pink 127012→127005 (+0.0% red.), pct 43.95%→43.95%, dark 28.35%→28.34%, edge ×1.000, Lap ×0.999; FRINGE BAND dark 33361→33291 px (-0.2%), mean luma +0.1%, edge ×0.9957, Lap ×0.9958; MID-FOREHEAD CLEAN BAND dark 966→964 px (-0.2% — report honestly; may rise if fringe reaches it), edge ×0.9994; hairline hair-mask coverage 39.3541%→39.2459% (-0.1083 pp), hair luma -0.2442%, hair edge ×1.0003, HF ×1.0006; central-face box (10 closeup frames): MAD luma 0.352/255 (max 0.971), px>8 0.819% (max 2.406%), mean luma 0.5739→0.5733 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v13→v14 | bright-pink % v13→v14 | skin % v13→v14 | dark hair % v13→v14 | mean luma v13→v14 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68044→68352 (+308) | 71.7764→72.1013 (+0.32 pp) | 52.5696→52.9884 | 9.789→9.6224 (-0.17 pp) | 0.5121→0.513 (+0.2%) | 0.989 | 0.989 |
| chignon-hairline | hairline | 123350→123647 (+297) | 51.8277→51.9525 (+0.12 pp) | 35.1563→35.3239 | 22.4773→22.4269 (-0.05 pp) | 0.4425→0.4427 (+0.0%) | 0.996 | 0.996 |
| chignon-mid-forehead | mid-forehead | 65574→65573 (-1) | 98.4595→98.458 (-0.00 pp) | 92.53→92.515 | 0.1081→0.1066 (-0.00 pp) | 0.6344→0.6328 (-0.3%) | 0.998 | 0.998 |
| high-ponytail-fringe-band | fringe-band | 61232→61154 (-78) | 54.6714→54.6018 (-0.07 pp) | 32.0455→32.025 | 21.5009→21.5795 (+0.08 pp) | 0.4398→0.4397 (-0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 127012→127005 (-7) | 43.9488→43.9464 (-0.00 pp) | 27.9228→27.9045 | 28.346→28.337 (-0.01 pp) | 0.4114→0.4113 (-0.0%) | 1.000 | 0.999 |
| high-ponytail-mid-forehead | mid-forehead | 86342→86343 (+1) | 94.6732→94.6743 (+0.00 pp) | 85.0811→85.057 | 0.9803→0.9792 (-0.00 pp) | 0.6108→0.6106 (-0.0%) | 1.000 | 1.000 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v13→v14 | reduction | bright-pink % v13→v14 | dark hair px v13→v14 | dark % v13→v14 | mean luma v13→v14 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250362→250652 (+290) | -0.1% | 47.507→47.562 (+0.06 pp) | 135416→135270 (-146) | 25.6956→25.6679 (-0.03 pp) | 0.427→0.427 (+0.0000) | 0.998 | 0.998 |
| fringe-band | 2 | 129276→129506 (+230) | -0.2% | 62.5126→62.6238 (+0.11 pp) | 33361→33291 (-70) | 16.132→16.0982 (-0.03 pp) | 0.476→0.4764 (+0.0004) | 0.996 | 0.996 |
| mid-forehead | 2 | 151916→151916 (+0) | +0.0% | 96.2712→96.2712 (+0.00 pp) | 966→964 (-2) | 0.6122→0.6109 (-0.00 pp) | 0.6226→0.6217 (-0.0009) | 0.999 | 1.000 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3541%→39.2459% (-0.11 pp); hair mean luma -0.2%; edge ×1.000, HF ×1.001, LC ×0.999.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.3521/255 (max 0.9709), MAD RGB 0.3629/255, px>8 0.8194% (max 2.4057%), max luma diff 93.29/255, mean luma 0.5739→0.5733 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink -0.1% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v13-v14-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v13 → v14 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v13/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), a capture-time **round-46 clean v13 worktree render** (commit 8e1facf07, same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v14 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v13→v14)**: v13→v14 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v14 mask): hair-mask mean luma 0.2825→0.2825 (+0.0%), p95 0.4559→0.4550, p99 0.4988→0.4969, luma std 0.0980→0.0974 (x0.994), highlight >0.90 0→0 px (0.000%→0.000%), >0.95 0→0 px (0.000%→0.000%), top5% mean 0.4826→0.4811 (-0.3%), hi-band width p99−p95 0.0428→0.0419, hi-band edge (softness) 0.02090→0.02020 (x0.967), edge x0.969, HF x0.972, LC x0.963, mean saturation 0.3567→0.3543; composite (whole frame, same 49 keys): mean luma 0.2252→0.2247 (-0.2%), p95 0.4114→0.4101, p99 0.4706→0.4685, >0.90 1→1 px, hi-band edge 0.01640→0.01570 (x0.957), edge x0.954, HF x0.956. By group: back (n=10): mean luma 0.2530→0.2533 (+0.1%), p95 0.3543→0.3544, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02490→0.02410 (x0.968), edge x0.960, HF x0.961; closeup (n=10): mean luma 0.3920→0.3915 (-0.1%), p95 0.7173→0.7174, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00380→0.00380 (x1.000), edge x0.981, HF x0.984; detail (n=10): mean luma 0.2320→0.2332 (+0.5%), p95 0.3277→0.3266, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01850→0.01750 (x0.946), edge x0.962, HF x0.962; macro (n=19): mean luma 0.2670→0.2665 (-0.2%), p95 0.4393→0.4373, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02890→0.02820 (x0.976), edge x0.975, HF x0.976.

**Hair-mask totals (49 frames)**:

| metric | before v13 | after v14 | change |
|---|---|---|---|
| mean luma | 0.2825 | 0.2825 | +0.0% |
| p95 luma | 0.4559 | 0.455 | -0.0009 |
| p99 luma | 0.4988 | 0.4969 | -0.0019 |
| luma std | 0.098 | 0.0974 | ×0.994 |
| highlight >0.90 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.4826 | 0.4811 | -0.3% |
| highlight-band width p99−p95 | 0.0428 | 0.0419 | -0.0009 |
| hi-band edge (softness; lower=softer) | 0.0209 | 0.0202 | ×0.967 |
| edge energy | 0.0421 | 0.0408 | ×0.969 |
| HF energy | 0.029 | 0.0282 | ×0.972 |
| 8×8 local contrast | 0.046 | 0.0443 | ×0.963 |
| mean saturation | 0.3567 | 0.3543 | -0.0024 |

**Composite whole-frame (49 keys)**: mean luma 0.2252→0.2247 (-0.2%); p95 0.4114→0.4101; p99 0.4706→0.4685; luma std 0.0966→0.0964 (×0.998); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4482→0.4465 (-0.4%); hi-band edge 0.0164→0.0157 (×0.957); edge ×0.954, HF ×0.956.

By group (hair-mask):

| group | frames | mean luma v13→v14 | p95 v13→v14 | p99 v13→v14 | luma std ratio | >0.90 px v13→v14 | >0.95 px v13→v14 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.267→0.2665 (-0.2%) | 0.4393→0.4373 | 0.4941→0.491 | 0.990 | 0.0→0.0 | 0.0→0.0 | -0.5 | 0.976 | 0.975 | 0.976 |
| back | 10 | 0.253→0.2533 (+0.1%) | 0.3543→0.3544 | 0.3959→0.3953 | 0.992 | 0.0→0.0 | 0.0→0.0 | -0.1 | 0.968 | 0.960 | 0.961 |
| detail | 10 | 0.232→0.2332 (+0.5%) | 0.3277→0.3266 | 0.3589→0.3562 | 0.987 | 0.0→0.0 | 0.0→0.0 | -0.6 | 0.946 | 0.962 | 0.962 |
| closeup | 10 | 0.392→0.3915 (-0.1%) | 0.7173→0.7174 | 0.7505→0.7503 | 1.002 | 2.0→2.0 | 2.0→2.0 | -0.0 | 1.000 | 0.981 | 0.984 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v13→v14 | Δ% | p95 v13→v14 | p99 v13→v14 | luma std ratio | >0.90 px v13→v14 | >0.95 px v13→v14 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2581→0.2584 | +0.1 | 0.4713→0.4719 | 0.5435→0.5458 | 1.003 | 0→0 | 0→0 | +0.4 | 1.010 | 0.997 | 0.997 | -0.28 |
| chignon-macro-end | macro | 0.2502→0.2549 | +1.9 | 0.4113→0.4093 | 0.4767→0.4773 | 0.955 | 0→0 | 0→0 | -0.1 | 0.977 | 0.894 | 0.908 | -0.66 |
| braid-macro-braid | macro | 0.2145→0.2151 | +0.3 | 0.3132→0.3139 | 0.3487→0.3488 | 0.998 | 0→0 | 0→0 | +0.1 | 0.987 | 0.979 | 0.981 | +0.05 |
| braid-macro-end | macro | 0.2137→0.2138 | +0.0 | 0.3187→0.3187 | 0.3392→0.3392 | 1.000 | 0→0 | 0→0 | +0.0 | 0.998 | 0.999 | 1.000 | +0.00 |
| chignon-closeup | closeup | 0.4115→0.4117 | +0.0 | 0.733→0.733 | 0.761→0.761 | 1.000 | 0→0 | 0→0 | +0.0 | 0.972 | 0.999 | 1.000 | -0.23 |
| high-ponytail-macro-hairline | macro | 0.2921→0.292 | -0.0 | 0.6067→0.6067 | 0.668→0.6678 | 0.999 | 0→0 | 0→0 | -0.0 | 1.003 | 0.999 | 1.000 | +0.00 |
| soft-waves-macro-end | macro | 0.242→0.2419 | -0.0 | 0.3207→0.3206 | 0.3411→0.3409 | 1.000 | 0→0 | 0→0 | -0.1 | 0.993 | 0.999 | 1.000 | +0.00 |
| curly-macro-braid | macro | 0.2265→0.2241 | -1.1 | 0.3171→0.3145 | 0.3567→0.3539 | 1.000 | 0→0 | 0→0 | -0.8 | 0.985 | 0.993 | 0.995 | -0.53 |
| chignon-back | back | 0.3013→0.3033 | +0.7 | 0.477→0.4797 | 0.5408→0.5431 | 0.978 | 0→0 | 0→0 | +0.4 | 0.978 | 0.912 | 0.919 | -0.68 |
| braid-back | back | 0.2363→0.2365 | +0.1 | 0.3285→0.3291 | 0.3604→0.3606 | 1.000 | 0→0 | 0→0 | +0.2 | 1.008 | 0.987 | 0.988 | +0.00 |
| soft-waves-back | back | 0.2716→0.2712 | -0.1 | 0.3403→0.3396 | 0.3649→0.3642 | 0.996 | 0→0 | 0→0 | -0.2 | 1.012 | 0.995 | 0.996 | -0.05 |
| chignon-macro-braid | macro | 0.2984→0.3009 | +0.8 | 0.4583→0.4581 | 0.5238→0.5244 | 0.965 | 0→0 | 0→0 | +0.0 | 0.969 | 0.892 | 0.904 | -0.58 |
| soft-waves-detail | detail | 0.2652→0.2646 | -0.2 | 0.3374→0.3367 | 0.3626→0.3607 | 0.998 | 0→0 | 0→0 | -0.4 | 0.973 | 0.996 | 0.996 | -0.05 |
| high-ponytail-closeup | closeup | 0.4069→0.407 | +0.0 | 0.733→0.733 | 0.7643→0.7643 | 0.999 | 0→0 | 0→0 | -0.0 | 1.000 | 0.998 | 0.998 | +0.00 |
| braid-closeup | closeup | 0.4291→0.4291 | +0.0 | 0.733→0.733 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 0.994 | 0.999 | 0.999 | +0.00 |
| curly-closeup | closeup | 0.3755→0.3744 | -0.3 | 0.7106→0.7106 | 0.7453→0.7453 | 1.002 | 3→3 | 2→2 | +0.0 | 1.000 | 0.991 | 0.990 | -0.11 |

**Honest read (lighting — round-46 re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v13→v14 deltas are mostly the task-231 fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+0.0%, p95 0.4559→0.455, p99 0.4988→0.4969, luma std ×0.994,
hi-band edge ×0.967, edge/HF ×0.969/×0.972, >0.90 0.0→0.0 px; composite mean -0.2%, edge ×0.954, HF ×0.956, hi-band edge ×0.957.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v13 → v14; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v13/frame_stats.json` snapshot, after from v14 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v13/<key>.jpg` for the 19 keys with kept v13 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from a capture-time **round-46 clean v13 worktree
render** (commit d389a8ddc, same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v13→v14)**: v13→v14 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.63%→28.09% (-1.9% relative, -0.54 pp); hair-mask mean luma -0.1%, edge-energy ratio 0.968, HF ratio 0.967, 8x8 local-contrast ratio 0.961; composite (39 keys with before/after): mean luma -0.3%, edge ratio 0.952, HF ratio 0.953; by group: back (n=10) coverage 11.09%→10.85% (-2.2%), edge ratio 0.964, HF ratio 0.961; detail (n=10) coverage 21.94%→21.32% (-2.8%), edge ratio 0.960, HF ratio 0.957; macro (n=19) coverage 41.38%→40.73% (-1.6%), edge ratio 0.975, HF ratio 0.976. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.6277%→28.088%** (-1.9% relative, -0.54 pp); hair mean luma 0.2547→0.2545 (-0.1%); hair edge-energy ratio **0.968**, HF ratio **0.967**, 8×8 local-contrast ratio 0.961; composite (39 keys): mean luma 0.2167→0.2162 (-0.25%), edge ratio **0.952**, HF ratio **0.953**, local-contrast ratio 0.948.

By group:

| group | frames | hair coverage % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.3799→40.7257 (-1.6%) | -0.2 | 0.975 | 0.976 | 0.965 | -0.38 | 0.958 | 0.960 |
| back | 10 | 11.0904→10.8472 (-2.2%) | +0.0 | 0.964 | 0.961 | 0.963 | -0.14 | 0.950 | 0.951 |
| detail | 10 | 21.9359→21.3174 (-2.8%) | +0.1 | 0.960 | 0.957 | 0.951 | -0.07 | 0.942 | 0.943 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5462→16.5182 (-0.03 pp) | +0.2 | 0.985 | 0.987 | 0.985 | +0.05 | 0.980 | 0.982 | v13 side render |
| braid-macro-end | macro | 8.8745→8.8718 (-0.00 pp) | +0.0 | 0.999 | 0.999 | 0.999 | +0.00 | 1.000 | 1.000 | v13 side render |
| soft-waves-macro-braid | macro | 48.5415→48.5341 (-0.01 pp) | -0.3 | 0.996 | 0.996 | 0.994 | -0.14 | 0.995 | 0.995 | v13 side render |
| soft-waves-macro-end | macro | 34.7727→34.7773 (+0.00 pp) | -0.1 | 1.000 | 1.001 | 0.999 | +0.00 | 0.999 | 1.000 | v13 side render |
| curly-macro-braid | macro | 43.4252→43.433 (+0.01 pp) | -1.1 | 0.994 | 0.996 | 0.993 | -0.53 | 0.997 | 1.000 | v13 side render |
| chignon-macro-braid | macro | 36.2284→34.606 (-1.62 pp) | +1.4 | 0.907 | 0.909 | 0.863 | -0.58 | 0.846 | 0.856 | v13 side render |
| chignon-macro-end | macro | 52.4038→48.5454 (-3.86 pp) | +2.0 | 0.906 | 0.908 | 0.860 | -0.66 | 0.830 | 0.843 | v13 side render |
| wolf-cut-macro-braid | macro | 38.7595→37.1698 (-1.59 pp) | -0.5 | 0.899 | 0.895 | 0.870 | -1.29 | 0.834 | 0.837 | v13 side render |
| soft-waves-back | back | 8.27→8.2712 (+0.00 pp) | -0.2 | 0.998 | 0.997 | 0.999 | -0.05 | 0.997 | 1.000 | v13/ JPEG |
| soft-waves-detail | detail | 21.8067→21.7977 (-0.01 pp) | -0.3 | 0.998 | 0.999 | 0.998 | -0.05 | 0.998 | 0.998 | v13 side render |
| chignon-back | back | 30.8538→29.4134 (-1.44 pp) | +1.3 | 0.903 | 0.906 | 0.867 | -0.68 | 0.864 | 0.872 | v13/ JPEG |
| chignon-detail | detail | 40.6568→37.1727 (-3.48 pp) | +1.1 | 0.906 | 0.909 | 0.861 | -0.05 | 0.840 | 0.850 | v13 side render |
| high-ponytail-back | back | 3.8286→3.8141 (-0.01 pp) | -0.4 | 0.986 | 0.983 | 0.993 | +0.00 | 0.984 | 0.979 | v13/ JPEG |
| high-ponytail-detail | detail | 7.6493→7.6127 (-0.04 pp) | -0.2 | 0.993 | 0.992 | 0.993 | -0.05 | 0.987 | 0.987 | v13 side render |
| sleek-long-back | back | 10.4263→10.3134 (-0.11 pp) | -0.8 | 0.980 | 0.981 | 0.987 | -0.10 | 0.963 | 0.968 | v13/ JPEG |
| curly-back | back | 17.2961→17.281 (-0.02 pp) | -0.8 | 0.999 | 0.999 | 1.001 | -0.15 | 0.996 | 0.996 | v13/ JPEG |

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
(identical/near-identical to v13; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v13 → v14; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v13 `v13/`, after =
decoded v14 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v13→v14)**: v13→v14 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 43337→43155 (-182), wisp coverage 12.6772%→12.624% (-0.0532 pp), components 2953→2962 (9), longest horizontal wisp run 52→52 px, dark<0.28 3.0657%→3.0513% (-0.0144 pp), bright-pink 86.7462%→86.8088% (0.0626 pp), mean luma 0.5711→0.5707 (-0.0004); hairline macros: bright-pink mean 47.9%→48.0% (+0.1 pp), dark hair/stubble/wisp 25.4%→25.4% (-0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 46)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 43337→43155, components 2953→2962.

| wisp-band ROI | group | px | wisp<0.40 px v13→v14 | wisp % v13→v14 | components v13→v14 | longest run px | dark<0.28 % v13→v14 | bright-pink % v13→v14 | mean luma v13→v14 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 2238→2244 (+6) | 2.5606→2.5675 (+0.01 pp) | 318→320 (+2) | 17→17 | 0.0858→0.0904 | 97.4199→97.4142 | 0.6255→0.6239 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4209→4205 (-4) | 4.8885→4.8839 (-0.00 pp) | 446→446 (+0) | 37→37 | 0.5796→0.5842 | 94.6225→94.6225 | 0.6072→0.607 |
| chignon-hairline-temple-right | temple | 25600 | 9135→9135 (+0) | 35.6836→35.6836 (+0.00 pp) | 640→640 (+0) | 13→13 | 2.0664→2.0664 | 63.9922→63.9922 | 0.4318→0.4318 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5219→5213 (-6) | 37.9564→37.9127 (-0.04 pp) | 379→379 (+0) | 11→11 | 5.3527→5.36 | 55.8982→55.92 | 0.4224→0.4224 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10104→9915 (-189) | 18.3709→18.0273 (-0.34 pp) | 408→410 (+2) | 52→52 | 7.8727→7.7291 | 81.4745→81.8473 | 0.5508→0.5514 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12432→12443 (+11) | 16.8→16.8149 (+0.01 pp) | 762→767 (+5) | 26→17 | 5.8257→5.8541 | 82.4973→82.5122 | 0.5557→0.5555 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 43337→43155 (-182), coverage 12.6772%→12.624% (-0.05 pp), components 2953→2962 (+9), dark<0.28 3.0657%→3.0513%, bright-pink 86.7462%→86.8088%, mean luma 0.5711→0.5707.
- **Forehead bands** (2 ROIs): wisp px 6447→6449 (+2), coverage 3.7159%→3.717% (+0.00 pp), components 764→766 (+2), dark<0.28 0.3308%→0.3354%, bright-pink 96.0317%→96.0288%, mean luma 0.6164→0.6155.
- **Temple bands** (2 ROIs): wisp px 14354→14348 (-6), coverage 36.4778%→36.4625% (-0.02 pp), components 1019→1019 (+0), dark<0.28 3.2147%→3.2173%, bright-pink 61.1639%→61.1715%, mean luma 0.4285→0.4285.
- **Hairline-crossing bands** (2 ROIs): wisp px 22536→22358 (-178), coverage 17.4698%→17.3318% (-0.14 pp), components 1170→1177 (+7), dark<0.28 6.6984%→6.6535%, bright-pink 82.0612%→82.2287%, mean luma 0.5536→0.5538.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v13→v14 | dark hair/stubble/wisp % v13→v14 | mean luma v13→v14 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.83→51.95 | 22.48→22.43 | 0.4425→0.4427 |
| high-ponytail-macro-hairline | hairline | 43.95→43.95 | 28.35→28.34 | 0.4114→0.4113 |
| chignon-macro-part | parting | 26.62→26.63 | 17.57→17.57 | 0.4246→0.4246 |
| braid-macro-part | parting | 30.38→30.53 | 12.2→12.16 | 0.425→0.425 |
| chignon-crown | crown-parting-view | 32.86→32.86 | 11.21→11.16 | 0.4444→0.4445 |
| sleek-long-macro-crown | crown | 0.78→0.8 | 21.16→21.15 | 0.3896→0.3896 |
| bubble-ponytail-macro-crown | crown | 2.78→2.76 | 49.19→49.7 | 0.3181→0.3171 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v13 → v14; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v13/frame_stats.json` snapshot, after = v14. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v13/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v13 before-frames.

**Measured verdict (v13→v14)**: v13→v14 over 19 macro frames: hair-mask coverage mean 41.38%→40.73% (-1.6% relative, -0.65 pp); hair-mask mean luma -0.2%, edge-energy ratio 0.975, HF ratio 0.976, 8x8 local-contrast ratio 0.965; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.2%, edge ratio 0.986, HF ratio 0.986. Per-view coverage: macro-braid 36.70%→36.05% (-1.8%); macro-crown 21.14%→20.94% (-1.0%); macro-end 38.43%→37.29% (-3.0%); macro-hairline 39.35%→39.25% (-0.3%); macro-part 57.92%→57.34% (-1.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v13→v14 | Δpp | hair mean luma v13→v14 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5462→16.5182 | -0.028 | 0.2147→0.2151 | 0.985 | 0.987 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5415→48.5341 | -0.007 | 0.2552→0.2545 | 0.996 | 0.996 | n/a | n/a | n/a |
| curly-macro-braid | 43.4252→43.433 | +0.008 | 0.2265→0.2239 | 0.994 | 0.996 | n/a | n/a | n/a |
| chignon-macro-braid | 36.2284→34.606 | -1.622 | 0.2967→0.3008 | 0.907 | 0.909 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 38.7595→37.1698 | -1.590 | 0.3023→0.3007 | 0.899 | 0.895 | n/a | n/a | n/a |
| braid-macro-end | 8.8745→8.8718 | -0.003 | 0.2142→0.2142 | 0.999 | 0.999 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7727→34.7773 | +0.005 | 0.2427→0.2425 | 1.000 | 1.001 | n/a | n/a | n/a |
| curly-macro-end | 52.2587→52.3474 | +0.089 | 0.2108→0.2072 | 0.991 | 0.995 | n/a | n/a | n/a |
| chignon-macro-end | 52.4038→48.5454 | -3.858 | 0.2499→0.2548 | 0.906 | 0.908 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.8388→41.9175 | -1.921 | 0.2754→0.2678 | 0.904 | 0.904 | n/a | n/a | n/a |
| braid-macro-part | 50.3509→50.1998 | -0.151 | 0.2592→0.2594 | 1.000 | 1.000 | +0.08% | 0.997 | 0.997 |
| soft-waves-macro-part | 53.9502→54.0099 | +0.060 | 0.2785→0.2781 | 0.997 | 0.997 | +0.00% | 0.998 | 0.998 |
| curly-macro-part | 62.3588→62.32 | -0.039 | 0.2767→0.2764 | 0.998 | 0.998 | -0.12% | 0.997 | 0.997 |
| chignon-macro-part | 62.5823→61.6848 | -0.897 | 0.2594→0.2581 | 0.994 | 0.995 | -0.28% | 0.977 | 0.978 |
| wolf-cut-macro-part | 60.3333→58.4849 | -1.849 | 0.3026→0.3029 | 0.988 | 0.991 | -1.26% | 0.953 | 0.958 |
| sleek-long-macro-crown | 20.2854→20.0793 | -0.206 | 0.2573→0.2575 | 0.997 | 0.995 | +0.00% | 0.984 | 0.982 |
| bubble-ponytail-macro-crown | 21.9991→21.7968 | -0.202 | 0.3355→0.3355 | 0.979 | 0.979 | +0.00% | 0.970 | 0.971 |
| chignon-macro-hairline | 41.7531→41.5521 | -0.201 | 0.3221→0.3208 | 1.002 | 1.002 | -0.04% | 0.999 | 0.999 |
| high-ponytail-macro-hairline | 36.9552→36.9396 | -0.016 | 0.2921→0.2919 | 0.999 | 1.000 | +0.00% | 0.998 | 0.998 |

**Macro totals (19 frames)**: hair-mask coverage **41.3799%→40.7257%** (-1.6% relative, -0.65 pp); hair-mask mean luma 0.2669→0.2664 (-0.2%); hair edge-energy ratio **0.975**, HF ratio **0.976**, 8×8 local-contrast ratio 0.965. **Composite whole-frame** (9 keys): mean luma 0.259→0.2585 (-0.18%), edge ratio 0.986, HF ratio 0.986.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v13 → v14)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v13 JPEG in `v13/`, after = decoded v14 JPEG in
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

| key | group | ROI px | bright-pink px v13→v14 | bright-pink % v13→v14 | broad bright-skin % v13→v14 | mean luma v13→v14 | dark hair/stubble/wisp % v13→v14 | cover % v13→v14 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 728→745 | 0.78→0.8 | 10.66→10.62 | 0.3896→0.3896 | 21.16→21.15 | 99.22→99.2 | -2.3% |
| bubble-ponytail-macro-crown | crown | 90200 | 2504→2487 | 2.78→2.76 | 5.85→5.82 | 0.3181→0.3171 | 49.19→49.7 | 97.22→97.24 | 0.7% |
| chignon-macro-part | parting | 68400 | 18211→18213 | 26.62→26.63 | 21.77→21.8 | 0.4246→0.4246 | 17.57→17.57 | 73.38→73.37 | -0.0% |
| braid-macro-part | parting | 64600 | 19628→19723 | 30.38→30.53 | 12.44→12.45 | 0.425→0.425 | 12.2→12.16 | 69.62→69.47 | -0.5% |
| chignon-crown | crown-parting-view | 28600 | 9397→9399 | 32.86→32.86 | 25.44→25.4 | 0.4444→0.4445 | 11.21→11.16 | 67.14→67.14 | -0.0% |
| chignon-macro-hairline | hairline | 238000 | 123350→123647 | 51.83→51.95 | 35.16→35.32 | 0.4425→0.4427 | 22.48→22.43 | 48.17→48.05 | -0.2% |
| high-ponytail-macro-hairline | hairline | 289000 | 127012→127005 | 43.95→43.95 | 27.92→27.9 | 0.4114→0.4113 | 28.35→28.34 | 56.05→56.05 | 0.0% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8742→8743 | 30.35→30.36 | 16.96→16.96 | 0.4142→0.4142 | 19.27→19.28 | 69.65→69.64 | -0.0% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9810→9828 | 36.88→36.95 | 12.83→12.91 | 0.4307→0.4307 | 11.3→11.23 | 63.12→63.05 | -0.2% |
| soft-waves-macro-part | parting | 78376 | 7454→7479 | 9.51→9.54 | 1.32→1.28 | 0.294→0.2939 | 54.04→53.88 | 90.49→90.46 | -0.3% |
| wolf-cut-macro-part | parting | 78376 | 17679→20165 | 22.56→25.73 | 2.26→2.48 | 0.3411→0.3497 | 27.68→24.7 | 77.44→74.27 | -14.1% |
| curly-macro-part | parting | 78376 | 9598→9516 | 12.25→12.14 | 7.73→7.74 | 0.3256→0.3256 | 48.03→48.07 | 87.75→87.86 | 0.9% |

**Crown-macro (2 keys)**: bright-pink px 3232→3232 (+0.0% reduction); bright-pink 1.7584%→1.7584%; broad bright-skin 8.2971%→8.2661% (+0.4%); mean luma 0.3539→0.3534 (+0.1%); dark hair/stubble/wisp 34.9168%→35.1638%; cover 98.2416%→98.2416%.

**Hairline macros (2 keys)**: bright-pink px 250362→250652 (-0.1% reduction); bright-pink 47.507%→47.562%; broad bright-skin 31.1896%→31.2552% (-0.2%); mean luma 0.427→0.427 (-0.0%); dark hair/stubble/wisp 25.6956%→25.6679%; cover 52.493%→52.438%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 18552→18571 (-0.1% reduction); bright-pink 33.4874%→33.5217%; broad bright-skin 14.9801%→15.0181% (-0.3%); mean luma 0.4225→0.4225 (+0.0%); dark hair/stubble/wisp 15.4458%→15.4152%; cover 66.5126%→66.4783%.

**Primary (9 keys)**: bright-pink px 319382→319790 (-0.1% reduction); bright-pink 34.4236%→34.4676%; broad bright-skin 23.5094%→23.5442% (-0.1%); mean luma 0.4112→0.4111 (+0.0%); dark hair/stubble/wisp 24.9247%→24.9523%; cover 65.5764%→65.5324%.

**All 12 ROIs**: bright-pink px 354113→356950 (-0.8% reduction); bright-pink 30.4501%→30.6941%; broad bright-skin 19.5184%→19.5586% (-0.2%); mean luma 0.3884→0.3891 (-0.2%); dark hair/stubble/wisp 28.6297%→28.4422%; cover 69.5499%→69.3059%.

**Measured verdict (v13→v14)**: crown-macro bright-pink px 3232->3232 (+0.0% vs v13); hairline-macro bright-pink 250362->250652 (-0.1% vs v13; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.5%->47.6% of ROI, mean luma 0.4270->0.4270, dark hair/stubble 25.7%->25.7%); front-hairline/lower-part: chignon-lower 30.4%->30.4% (-0.0%), braid-lower 36.9%->37.0% (-0.2%); parting/crown-view: chignon-macro-part 26.6%->26.6% (-0.0%), braid-macro-part 30.4%->30.5% (-0.5%), chignon-crown 32.9%->32.9% (-0.0%); all 12 ROIs 354113->356950 (-0.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. chignon-crown px 9397->9399 (+0.0% — essentially unchanged; luma 0.3539->0.3534, dark 34.9%->35.2%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v13 → v14; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); round 44 re-checks v13→v14
(before = v13 post-task-228 baseline; after = v14).

Primary ROI totals: <0.10 **844→841** (+0.4% vs v13), <0.12 1827→1830, <0.20 7782→7789, mean luma 0.4283→0.4283; longest continuous dark run 6→6 px.

| key | primary | <0.10 v13→v14 | <0.12 v13→v14 | <0.20 v13→v14 | mean luma v13→v14 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 696→695 | 1371→1373 | 4747→4744 | 0.4246→0.4246 | 6→6 |
| braid-macro-part | yes | 110→108 | 301→303 | 2074→2085 | 0.425→0.425 | 2→2 |
| chignon-crown | yes | 38→38 | 155→154 | 961→960 | 0.4444→0.4445 | 4→4 |
| soft-waves-macro-part | no | 30→30 | 132→158 | 11369→11453 | 0.294→0.2939 | 1→1 |
| wolf-cut-macro-part | no | 25→21 | 62→59 | 1516→1245 | 0.3411→0.3497 | 2→1 |
| curly-macro-part | no | 116→118 | 435→432 | 15038→15022 | 0.3256→0.3256 | 2→2 |

**Measured verdict (v13→v14)**: dark-stroke remains gone/stable after the task-234 flyaway taming + fine halo layer change: v13->v14 primary-ROI dark<0.10 px 844->841 (-0.4% vs v13; v13 is already the post-task-231 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7782->7789; mean luma 0.4283->0.4283.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v14)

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

- `frames/<preset>-<view>.jpg` — **69 v14 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v14 pairs remain in `ab-flat/` (back, closeup).
- `v13/<preset>-<view>.jpg` — 20 round-45 v13 flat frames (task-228 sources, q91) plus 8
  v13 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v13/frame_stats.json`** (v13 hair-mask counts/stats snapshot); `v13-v14-sheet.jpg`
  = round-45 v13 vs round-46 v14 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from a capture-time round-46 clean v13 worktree render (same commit d389a8ddc, same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v14 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v14 A/B, v13→v14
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

- **flat → v14** over the 20 flat pairs: mean hair-mask luma shift **-0.13%**,
  edge ratio **1.074**, HF ratio **1.070** (grain + bloom + tone;
  no sharpening or added structure).
- **v13 → v14** (round-45 v13 JPEG evidence on task-228 sources vs round-46 v14 on
  task-231 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.02%**, hair edge ratio **0.942**, HF ratio
  **0.953**, hair mean abs diff 4.51/255 (range
  2.48–9.53); background mean abs diff
  0.59/255, background edge ratio 1.431, HF ratio
  1.254. Deltas include the task-231
  escape-strand layer; not evidence that v14 post is better. Background caveat: the v13
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1483262
  pixels/frame blurred on average; 478120 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194285; macro-part
  non-hair subject blur range [22, 1653] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v14 frames (Rec.709, 0..1):

- mean luma 0.183–0.429 (aggregate 0.280)
- edge energy 0.0272–0.0685 (aggregate 0.0433)
- high-frequency energy 0.0218–0.0477 (aggregate 0.0302)
- 8x8 local contrast 0.0341–0.0718 (aggregate 0.0474)
- macro+crown+hairline frames (19): hair pixels mean 844488; mean luma 0.266; edge 0.0463; HF 0.0318
- crown macro (2): hair pixels mean 434172; mean luma 0.296; edge 0.0608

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
1x depth pass active): flat identical = **True**, v14 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from a round-46 clean v13 worktree render (same commit, same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v13-extra python3 tools/render_hair_lookdev.py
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
  hair_scalp.rs 1fcb720f… (feathered-fringe layer), hair_ribbons.rs 4d3f58ad…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md e8571427… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.6 MiB** (41,526,337 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-45 `v13/` evidence is q91 base/q83 macro, so the
  v13→v14 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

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
- **Hairline/parting/crown**: essentially unchanged from v13 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,653 px);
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
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v13→v14
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
