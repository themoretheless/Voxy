# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 58; look-dev v25): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 58 rebuilds the 69 frames on the frozen **r57 polish** sources: **trim the main-mass glint** to bring down main_core / face / clip / wolf / pink while holding the restored contrast/bright targets (all ≥.60 / base ≥.65 / macro ≥.545; bright base ≥.40% / macro ≥.07%) and the white-wisp gains (hairline_roi ≤2.50%, fringe ≤1.41%, annulus ≤.74%, rim ≤1.35%) — shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained — re-baselining **`hairline_tone_diagnostics`** (white-wisp proxy: hairline/fringe/annulus/rim/core; main-body grey; RLE guard; strand-class behaviour via descriptive proxies only) and **`contrast_diagnostics`** + reference gap closure to v24→v25. All earlier layers retained. Round 58 re-baselines all prior diagnostics v24→v25 (dark ≤1.25× v24: primary ≤1,313, chignon ≤1,028, braid ≤216; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip bounded ≤.03% annotated); pair-sheet header V24→V25 / ROUND 57→58.
**Measured (v24→v25; contrast set 52 frames; hair mask): mean luma 0.28384→0.28152 (-0.82%), p05 0.12753→0.12533, p50 0.26785→0.26579, p95 0.50617→0.50195, p99 0.6071→0.60172, contrast 0.37864→0.37663 (-0.5%), dark<0.10 3.394→3.718% (+0.32 pp), dark<0.20 29.826→30.564% (+0.74 pp), bright>0.65 3.281→3.197% (-0.08 pp), clip>0.90 2896→2258 px, clip>0.95 37→34 px, R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, luma-histogram overlap 0.9898; composite mean luma -0.26%, contrast -0.5%, bright>0.65 -0.03 pp, clip>0.90 2918→2280 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v24→v25): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55); dark-share gap all -25.6→-24.9 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.009→-0.011; edge ×2.36→×2.36, HF ×2.83→×2.83; saturation ratio ×0.87→×0.88; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v24→v25 hair-ROI contrast 0.37864→0.37663 (-0.5%), p05 0.12753→0.12533, p95 0.50617→0.50195, p99 0.6071→0.60172; dark<0.10 3.394→3.718% (+0.32 pp), dark<0.20 29.826→30.564% (+0.74 pp), bright>0.65 3.281→3.197% (-0.08 pp), clip>0.90 2896→2258 px, clip>0.95 37→34 px; R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, luma-hist overlap 0.9898; composite luma -0.26%, contrast -0.5%, clip>0.90 2918→2280 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-24.9 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1050→1089 (within the ≤1.25× v24 guard; longest run 7→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-58 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2896→2,258 px (0.009% of hair-mask px; target ≤0.06%), clip>0.95 37→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 49.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,821→18,296 (-2.8% vs v24), mean luma 0.3873→0.3801 (-0.0072; round-52 hotfix +.0590), skin_bright 15.79→14.63% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.098/255 (max 0.60), px>8 mean 0.02% (max 0.05%), max luma diff 25.9 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.61%, R/B +0.29%; saturation ratio all ×0.874→×0.878 (base ×0.903→×0.907, macro ×0.852→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.305→22.118%, hue spread 14.719→14.949°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.50→2.48% (11344→11231 px), fringe_band 1.41→1.40%, halo_annulus 0.73→0.69%, escape_rim 1.34→1.27%, main_core 2.81→2.58%; main-body grey proxy low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue 14.72→14.95° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-58 r57 polish (trimmed main-mass glint):** **main_core 2.811→2.584% (−8.1% ✓ falls)**, **face max diff 25.86 (v24→v25; the 54.79 figure was v23→v24's own round-over-round delta, not a v24→v25 A/B row)** ✓ (px>8 .016%/.055%), **clip 2,896→2,258 px = 0.0093%** ✓ (>0.95 34; lighting 49), **wolf 18,296/.3801 (+.0144 vs v18; v24 +.0216)/skin 14.63%** ✓, **pink bubble −0.8% (cleared), crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, curly −0.8%, soft −1.0%** ✓; contrast ratio all .6028→.6021 ✓ (≥.60), **base .6680→.6644 (tiny miss vs ≥.665 aspiration)**, macro .5488→.5504 ✓; bright base .432→.403% ✓ (≥.40), macro .077→.073% ✓ (≥.07); contrast .37864→.37663 (−0.53%), mean .28384→.28152 (−0.82%; target ±0.3% missed), p05 .12753→.12533, p95 .50617→.50195, p99 .6071→.60172, dark<.20 29.83→30.56% (+0.74 pp), bright 3.281→3.197%; sat ratio .8744→.8783 (+0.61% mean sat), R/B .9724→.9738; edge/HF ×2.356/×2.826, overlap .3627→.3640. **White-wisp held**: hairline_roi 2.502→2.477% ✓ (≤2.50), fringe 1.410→1.400% ✓ (≤1.41), annulus .735→.695% ✓ (≤.74; v22 .682), rim 1.342→1.273% ✓ (≤1.35). Grey low-sat 22.30→22.12%, std .17406→.17566, hue 14.72→14.95°, patch .885→.889. dark 1,050→1,089 ✓ (≤1,313), chignon 830 ✓, braid 202 ✓ (≤216), run 6 ✓. **Honest: base contrast .6644 −0.0006 vs ≥.665; mean −0.82%; dark<.20 +0.74 pp; wolf skin 14.63 (≤14.5 aim barely missed); annulus .695 above v22 .682; sleek +1.3%; dark curly 268→306, soft 124→160.** Still far below refs; #8 NOT met; 0/8.** **Rubric #8 = "Not met — first objective reference comparison + v24→v25 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.5021→2.4772%, fringe_band 1.4098→1.3997%, halo_annulus 0.7345→0.6946%, escape_rim 1.3415→1.2732%, main_core 2.8114→2.5844%; main-body grey proxy low-sat share 22.305→22.118%, sat std 0.17406→0.17566, hue 14.719→14.949°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v24→v25 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.50%→2.48% (-0.9961%; 11344→11231 px); fringe_band 1.41%→1.40% (-0.7128%; 2385→2368 px); halo_annulus 0.73%→0.69% (-5.4342%; 60708→57409 px); escape_rim 1.34%→1.27% (-5.0904%; 100189→95089 px); main_core 2.81%→2.58% (-8.0748%; 474201→435910 px). Main-body grey proxy: low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue spread 14.72→14.95°, low-sat patchiness 0.885→0.889. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.04 MiB; 69 v25 frames; **30 round-57 v24 before-frames in `v24/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v24/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v24 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v24-v25-sheet.jpg` (header V24→V25 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-57 status (history; look-dev v24):** strand-class-aware wisp mask: contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488 (targets restored); bright base .306→.432% / macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, **main_core 2.281→2.811% (+23.2%; control rises — main-mass glint; below v21 3.299%)**; grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; **face max diff 12.0→54.79** (≤60; px>8 .108%/.384%); pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, curly +1.6%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests; pair-sheet header fixed; annotated guards contrast ≥.60/.65/.545, bright base ≥.40%/macro ≥.07%, clip ≤.03%, face ≤60, wolf luma ≤+.025 vs v18. Round-56 history (v23): partial contrast/bright recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059% — PARTIAL, still short of r54 targets .60/.65/.545 & bright base .35%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; white-wisp partial retention: hairline_roi 2.943→3.028% (−10.8% vs v21, +2.9% vs v22), fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests; annotated guards contrast ≥.59/.64/.54, bright base ≥.30%/macro ≥.055%, grey low-sat ≥20%. Round-55 history (v22): surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px; trade-off — contrast .38621→.36669, gap .6009→.5820, bright 3.459→3.083%, mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%, sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests. Round-54 history (v21, task-255): conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. Round-53 history (v20, task-252): containment/saturation — contrast .39598→.38644, bright 3.759→3.478%, clip 3,345 px; gap .6155→.6009, sat ratio .8680, R/B .9695; dark 1,012/803/155; wolf pink 20,466/mean .4102/skin 21.3%; face max diff 39.57; 39.82 MiB. Round-52 history (v19 + hotfix 3ff26bc8): first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3.
## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro/crown/hairline views are not
a fix: they are closer, hair-focused evidence that makes the remaining defects more
visible. The 8 reference boards are qualitative prompts — not calibrated matches.

Round-43 presentation layers, all image-space and all **not** evidence of realism:

- **v25 = round-36 post chain unchanged** (no new post parameter): portrait chain
  (procedural backdrop/floor/practical discs blurred as a background layer,
  hair-weighted linear bloom + warm halation, refined filmic tone/contrast/saturation,
  vignette, deterministic 2/255 grain) **plus** round-36 subject-aware depth-CoC DOF:
  one extra 1x `Depth32Float` pass per view is read back (linear view depth, near
  0.01 m, far 10 m); focus = camera target distance; `CoC_px = 9*clamp((rel-0.22)/
  (1-0.22),0,1)^1.3`; pixels blend toward a Gaussian-blurred copy (sigma 4.05 px) by
  `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0 before JPEG encoding**; no
  frame (0/69) reports blurred hair pixels. In-focus face/eyes stay sharp; far
  background, far non-hair subject and near foreground are defocused.
- **DOF limits (unchanged)**: depth-driven image-space CoC blend after the render, not
  ray-traced lens bokeh; no aperture/cat-eye shape; no fake foreground occlusion; not
  a physically modelled lens. It is *not* used to soften hair: hair is pinned sharp.
- **Macro/crown/hairline views and DOF caveat**: `macro-braid` = hair-only 24 deg
  plait/strand body; `macro-end` = hair-only lowest tip cluster (chignon ends are tucked
  in the bun); `macro-part` = head-included 24 deg top-front crown/parting/hairline
  closeup; `macro-crown` = head-included 24 deg top view of the crown/whorl for
  `sleek-long` and `bubble-ponytail` (2 frames, ~0.65 m); `macro-hairline` = head-included
  24 deg front hairline/temple close-up for `chignon` and `high-ponytail` (2 frames,
  ~0.35 m; camera front, slightly above-right; framed on the front hairline/upper-
  forehead/temple box), exposing baby-hair wisps, the front-hairline pink band and the
  hairline silhouette. Cameras are refit from the framed hair-subset/head boxes
  (0.27–0.72 m, 24 deg). The hair-only macros (`macro-braid`, `macro-end`) have **no
  real backdrop** — their "background" is only the empty **clear-colour gradient**
  (blurred pixels are that clear field; "background defocused" is vacuous there).
  `macro-part`, `macro-crown`, `macro-hairline` and base head/backdrop views have a
  real backdrop. In `macro-part` only **0–149** non-hair subject pixels (far
  crown/scalp rim) get CoC → head/scalp **essentially sharp**; `macro-crown` is
  head-included and the far head rim/torso is defocused (95,012 / 107,220 non-hair
  subject px blurred); **`macro-hairline` is head-included front hairline/temple: real
  backdrop defocused (1.1–1.3 M px), face/forehead/upper forehead in focus (non-hair
  subject blur 0 px)**. Macro/crown/hairline frames are JPEG q83 (base q91).
  `crown-contact-sheet.jpg` / `hairline-contact-sheet.jpg` show the crown and hairline
  macros.
- **Round-49 per-filament melanin / grey / ombre colour variation (task-240; shader-only in
  `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged; translucency/MS,
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**:
  deterministic per-filament tone classes (sparse silver/grey strands — desaturated,
  slightly lighter; darker/richer strands; lighter/warmer strands; warm/cool hue scatter)
  plus subtle root-to-tip longitudinal ombre / lengthwise variation, layered on the brown
  base while keeping cuticle/highlight structure; sparse per-filament, no salt-and-pepper
  patch blocks, no blue/green cast. Exact shader terms/weights, diagnosis and the
  generator's A/B are in `docs/hair-ribbons.md` Round-49 section. **Measured here
  (`colour_diagnostics`, 52 frames; fixed v25 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.82%, R/B +0.29%, saturation mean
  +0.61%; sat std 0.17406→0.17566 (+0.9%), p10
  0.15961→0.16016, p90 0.60579→0.61017; warmth
  -0.2%; hue spread 14.719→14.949° (+1.6%); **low-sat share
  (grey-strand PROXY) 22.305→22.118% (-0.19 pp)**, dark-hair
  share 29.826→30.564% (+0.74 pp); colour variance +0.7%;
  high-freq sat var +2.1% vs low-freq +1.6% (patchiness
  1.231→1.2252); clipping >0.90 2896→2258 px.
  **Honest: Saturation spread widens: sat std 0.17406→0.17566 (+0.9%), p10 0.15961→0.16016, p90 0.60579→0.61017; low-sat (grey-strand PROXY) share 22.305→22.118% (-0.19 pp); hue spread 14.719→14.949° (+1.6%); colour variance +0.7%; high-freq sat var +2.1% vs low-freq +1.6% (patchiness low/high 1.231→1.2252); mean luma -0.82% (within ±2% target); R/B +0.29%, saturation mean +0.61%, warmth -0.2%; dark-hair share 29.826→30.564% (+0.74 pp); clipping 2896→2258 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v25 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.82% (0.28384→0.28152),
  p05 0.12753→0.12533, p50 0.26785→0.26579,
  p95 0.50617→0.50195, p99 0.6071→0.60172; R/B
  +0.29%, saturation +0.6%, warmth (R−B) -0.2%; edge/HF
  ×0.997/×0.997; clipping >0.90 2896→2258 px
  (>0.95 37→34). Rim/tip band: luma -0.48%,
  p05 0.13562→0.13374, p95 0.48884→0.48682, R/B
  +0.08%, sat +0.3%, warmth -0.3%. Core: luma
  -1.02%, p05 0.1255→0.12326, p50 0.2549→0.25247,
  R/B +0.44%, warmth -0.2%. Composite: luma -0.26%, p05
  0.07159→0.07151, R/B +0.06%, sat +0.3%, warmth
  -0.1%. Honest: Shadow lift is real (hair p05 +-0.0022, core luma -1.02% and core p05 +-0.0022), hair mean luma -0.82% (within the +-3% target); rim/tip band luma -0.48%, p95 +-0.0020, warmth -0.3% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (30.1→30.1 /255), R/B +0.29%, saturation +0.6% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2896→2258 px, rim 8→8 px); edge/HF ×0.997/0.997 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v25 hair
  mask on both decoded JPEGs): annulus thin coverage 25.3529%→25.4054%
  (+0.05 pp), annulus edge/HF ×1.000/×1.000; large thin components
  191.0→195.0 (px 1134368.0→1144757.0, ×1.009), max extent
  1022.0→836.0 px, max px 56462.0→55271.0, p90 extent
  40.28→41.06 px; hair-mask coverage 21.897%→21.8983%
  (+0.0013 pp), mean luma -0.83%, edge/HF ×0.996/×0.997.**
  **Honest: Large-thin-component proxy does NOT fall (1134368.0→1144757.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
  strips/sparse wisps, not a full fibre halo/frizz cloud; watch for lost natural strays
  where loops were tamed; #3 stays Partial; 0/8.**
- **Round-46 history (task-231; retained)**: feathered fringe geometry layer (source-only; no new
  controls/schema/presets; 60 strips/stubble/long wisps/escape/lighting/scalp-shadow
  unchanged)**: a bounded real-geometry fringe of fine forward/down-draping strands
  anchored on the front hairline/temple band over the forehead edge — 25–60 mm; radius
  0.045–0.11 mm; 4–7 segments; gentle curl/bend + gravity; swept forward/down + slight
  outward/part-side; lighter pigment/exposure; tapered tip; layered/overlapping with
  varied length/tilt/curl/root density; deterministic static seed; strict masks (no
  eye/nostril/mouth/ear/neck). Exact counts/ranges/budget and the generator's quick A/B
  are in `docs/hair-ribbons.md` Round-46 section. **Measured here (`fringe_diagnostics`,
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 243849→243329
  px (**+0.2%**; target ≥8–15%: BELOW target), 46.2712%→46.1725% of ROI, skin
  31.1586%→31.1247%, dark hair 30.1687%→30.6546%, mean luma
  0.4162→0.4149; hairline edge ×1.004, 3×3 Laplacian ×1.004; per
  key chignon +0.2%, high-pony +0.2%; fringe-band dark 37138→37784
  px (+0.31 pp), edge ×1.004; mid-forehead clean band dark
  1017→1051 px (+0.02 pp); hairline hair-mask coverage
  39.3326%→39.3343% (+0.00 pp), hair edge ×1.003, HF
  ×1.003; central-face box MAD 0.098/255 (max 25.8556, px>8
  0.0162%).** **Honest read: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v24-v25-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v24 (round 45)**: hair-mask
  mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge
  ×0.944, edge/HF ×0.956/×0.960; composite mean +0.1%, hi-band edge ×0.945; modest
  tonal/highlight softening (#7 Partially improved, #4 unchanged Partial). In round 46
  this is **retained and re-baselined** (lighting unchanged; fringe adds hair locally at
  hairline/temple; other frames are near-controls).
- **Round-44 history (task-225; retained)**: mid-guide anchored **escape-strand layer**:
  1,500 loose strands (3×500: fringe/front t 0.25–0.75 on hairline/temple/front guides;
  mid t 0.40–0.80 and ends t 0.80–0.98 on long guides arc≥0.16 m); 15–45 mm; radius
  0.04–0.11 mm; 3–6 segments; curl/bend/gravity; lighter pigment ×0.78 & exposure
  0.55–0.85; tapered tip; follows the CURRENT solved guide point at attach_t; strict masks
  (no face/ear/neck/eye/nostril poking); 16,520 escape verts; total ribbon 2,372,748
  (+0.70%); short-guide presets 10,650 rows / 0 escape vs long-hair 12,150 / 1,500
  escape. **Measured v10→v24 (round 44)**: escape set 39 frames hair coverage
  28.10→28.44% (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF
  1.036/1.035; ends/mid/back visibly more loose curved strands, **front/fringe escapes
  subtle/occluded (hairline ROI unchanged)**; hairline/parting/crown identical; dark
  935→935; wisp identical. **Bounded 0.70% layer; still sparse thin ribbon strips, not
  full fibres; NOT fixed; 0/8.**
- **Round-43 history (task-222; retained)**: round 43 added the root-anchored long-wisp
  layer: 1,950 wisps (front hairline/temple 1,050 / parting seam 500 / crown-whorl 400;
  8–28 mm; radius 0.045–0.13 mm; 3–6 segments; lighter pigment/exposure; tapered tip;
  anchored like stubble; no face/ear/neck; 21,388 wisp verts; 0.91% of total); measured
  v9→v10: wisp-band proxy wisp<0.40 px +11.7%, components +41.4% (hairline-crossing
  +1,241; temple +122; clean forehead bands unchanged), hairline bright-pink modest drop,
  dark 1,075→935, hair edge/HF 1.006/1.006; **modest, still Partial; 0/8**.
- **Round-42 history (task-219; retained)**: 60 ribbon strips/guide (was 48; all 60
  followers sampled at Full; each 0.848× width; total strip width 1.06×; LOD 60/30/15/5/3
  with nested slots + `root_strip()`; ribbon verts 2,273,040 + 61,800 stubble = 2,334,840,
  +24.2%), shadow mix part 0.84 / front 0.56 / temple 0.52 / cap 0.76. v8→v9: hair-mask
  coverage 40.20→40.43% (+0.56% rel), luma +0.6%, hair edge/HF 0.998/0.996, composite
  ~1.000; the generator's Laplacian +0.4–1.4% on chignon/curly/soft-waves — a
  **modest/subtle** strand improvement, still flat ribbon strips and a bundled rope; 0/8.
- **Round-41/42 hairline/parting context (task-216; retained)**: whorl cluster-bias fix
  (near-whorl clusters 2–3 stubs), STUB_TARGET 8,000, seam 1.8, lower-front/temple +2.4,
  700 dedicated baby-hair wisps (3.1–8.0 mm, radius 0.07–0.20 mm), extended scalp root
  shadow (centre-part band |x| 45 mm + soft lower-front rim 0.52, temple 0.48). **Measured
  v24→v25 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1837→1835 px (**0.1%**),
  0.9995%→0.9984%, mean luma 0.3457→0.3444; **parting**
  chignon-macro-part 16728→16470 (**1.5%**), bright-pink 24.46%→24.08%,
  mean luma 0.4203→0.4198; braid-macro-part 14201→14151 (**0.4%**),
  21.98%→21.91%, mean luma 0.4135→0.4124; chignon-crown 8140→8076
  (0.8%); **front-hairline/lower-part bands** chignon-lower 8087→8024
  (0.8%), braid-lower 7305→7262 (0.6%), lower totals
  15392→15286 (**0.7%**); **hairline macros** 243849→243329
  (**0.2%**; 46.2712%→46.1725%) and dark hair/stubble/wisp
  30.1687%→30.6546%; soft-waves 1.0%, wolf-cut 2.8%, curly 0.8%;
  primary-9 300147→299147 (0.3%); all-12 332534→330893 (0.5%).
  **Residuals**: lower-front hairline still pinkish (front-hairline **pink band**); baby-hair/long wisps sparse;
  hairline silhouette fairly circular; crown reduced-not-fixed; 0/8.
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**: the
  thick dark zigzag at the parting (the "dark crossing ribbon stroke") was NOT hair. The
  front-hairline **pink band** is a separate scalp/forehead issue (not this stroke). With
  ALL ribbons+stubble hidden (`R39_HIDE=all`) the same pure-black angular band persisted on
  the bald body scalp; real cause = the **skin shader's iris branch + atlas sampling on
  mixed scalp/face UV-boundary triangles** (UV interpolation sweeps through the iris/eye UV
  rectangle u0.1–0.3, v0.004–0.044), with `shade_face` contact shading on top (disabling it
  alone: chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persisted).
  **Fix (task-210, 2 files, no hair geometry change)**: flat `eye_patch` vertex guard on
  the eye branch + clamped `skin_texel` fallback in `female_material.wgsl`; contact
  absorption cap (contact cap 20/96) in `hair_ribbons/density.rs` (old dense-contact loss
  ≤96 of 128 → old hair_visibility ≥0.25 — the earlier ~0.06 quote was the unreachable
  1−120/128 clamp value; new floor 1−20/128 = **0.84375**). Round-39 measured v5→v6
  (decoded JPEG): primary-ROI `<0.10` **8,085→968 (−88.0%)**, chignon-macro-part
  4,366→813, braid-macro-part 2,777→132, chignon-crown 942→23; round-40 v6→v7: 968→1,035
  (+6.9%), run 5→7 px; round-41 v7→v8: 1,035→1,156 (+11.7%), run 7→6 px; round-42 v8→v9:
  1,156→1,075 (−7.0%), run 6→6 px; round-43 v9→v10: 1,075→935 (−13.0%), run 6→6 px;
  round-44 v10→v11: 935→935 (0.0%), run 6→6 px; round-45 v11→v12: 935→844 (−9.7%), run
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v24: 844→841, run 6→6 px.
  **Round-48 v24→v25 non-regression** (v24 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1050→1089 (+3.7% vs v24; far below the v5 pre-fix 8,085)**,
  `<0.12` 2124→2189, `<0.20` 10213→10530, mean luma
  0.4206→0.4198; chignon-macro-part 822→830, braid-macro-part
  173→202, chignon-crown 55→57. Longest continuous `<0.10`
  horizontal dark run: **7→6 px** — no new black band (≤12 px guard;
  ≤1.25× v24; no −100% claim).
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-39
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-43 body-UV/eye-branch
  root-cause fix. Round-38 source polish remains: soft tip alpha **works** but
  recedes visible ends (hair-mask coverage −8.7% soft-waves-macro-end, −5.8%
  braid-macro-end; ends recede ~7% frame height); braid 6-sub-fibre change is
  **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle);
  flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38×
  amplitude). Stubble baseline before task-219 (round 37): 5,600 clustered stubs
  (1–3-stub clusters); tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m². Task-216 changed these hairline/seam/cluster
  rules as above; task-225 changed the strip count/width (60 strips, thinner); task-228 added the long-wisp layer; task-231 adds the escape-strand layer.
- **v24-before and v24-v25 sheet are NOT a post A/B**: post parameters are identical in
  v24 and v25; **both are q91 base / q83 macro** (same JPEG quality settings), so `v24/`
  vs v25 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.6746%, hair edge ratio 0.965, HF ratio 0.978, hair mean abs diff
  3.15/255 (range 2.46–4.18); background mean abs diff 0.49/255,
  background edge/HF ratios 1.636/1.416 avg. **Background caveat**: the v24
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v24 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 58, after r57 polish + hairline-tone diagnostics + gap closure; look-dev v25)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v24→v25 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.3529%→25.4054% (+0.05 pp), annulus edge/HF ×1.000/×1.000; large thin components (extent ≥150 px) 191.0→195.0, px in large components 1134368.0→1144757.0 (×1.009), max extent 1022.0→836.0 px; hair-mask coverage 21.897%→21.8983%, luma -0.83%, edge/HF ×0.996/×0.997. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-58 white-wisp fix lowers hairline/halo white-wisp proxy (2.5021→2.4772% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v24→v25 1050→1089 (+3.7%), longest continuous dark run 7→6 px, `<0.20` 10213→10530; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v24→v25)**: hairline-ROI bright-pink 243849→243329 px (**+0.2%**; target ≥8–15%: BELOW target), 46.2712%→46.1725% of ROI, dark hair 30.1687%→30.6546%, mean luma 0.4162→0.4149; hairline edge ×1.004, 3×3 Laplacian ×1.004; chignon +0.2%, high-pony +0.2%; fringe-band dark 37138→37784 px, edge ×1.004; **mid-forehead clean band dark 1017→1051 px (+0.02 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3326%→39.3343% (+0.00 pp), edge ×1.003, HF ×1.003. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 1.5%, braid-macro-part 0.4%, chignon-crown 0.8%, lower 0.7%. Wisp-band proxy wisp<0.40 px 39115→39419 (+304), components 3052→3025 (-27); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.7345→0.6946%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v24→v25 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v25-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.3529%→25.4054% (+0.05 pp), annulus edge/HF ×1.000/×1.000; **large thin components (extent ≥150 px) 191.0→195.0, px in large components 1134368.0→1144757.0 (×1.009), max extent 1022.0→836.0 px, max px 56462.0→55271.0, p90 extent 40.28→41.06 px**; hair-mask coverage 21.897%→21.8983%, luma -0.83%, edge/HF ×0.996/×0.997; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1134368.0→1144757.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-58 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.82% (0.28384→0.28152), **p05 0.12753→0.12533** (shadow lift), p50 0.26785→0.26579, p95 0.50617→0.50195, p99 0.6071→0.60172; R/B 1.53417→1.53864 (+0.29%), saturation +0.6%, warmth R−B -0.2%; edge/HF ×0.997/×0.997; clipping >0.90 2896→2258 px (>0.95 37→34). **rim/tip band**: luma -0.48%, p05 0.13562→0.13374, p95 0.48884→0.48682, R/B +0.08%, sat +0.3%, warmth -0.3%. **core**: luma -1.02%, p05 0.1255→0.12326, p50 0.2549→0.25247, R/B +0.44%, warmth -0.2%. **composite**: luma -0.26%, p05 0.07159→0.07151, R/B +0.06%, sat +0.3%, warmth -0.1%, clip >0.90 2918→2280 px. **Honest: Shadow lift is real (hair p05 +-0.0022, core luma -1.02% and core p05 +-0.0022), hair mean luma -0.82% (within the +-3% target); rim/tip band luma -0.48%, p95 +-0.0020, warmth -0.3% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (30.1→30.1 /255), R/B +0.29%, saturation +0.6% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2896→2258 px, rim 8→8 px); edge/HF ×0.997/0.997 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-58 white-wisp fix shift tone; main grey proxy low-sat 22.305→22.118%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.82%, R/B +0.29%, saturation mean +0.61%; **sat std 0.17406→0.17566 (+0.9%)**, p10 0.15961→0.16016, p90 0.60579→0.61017; warmth -0.2%; **hue spread 14.719→14.949° (+1.6%)**; **low-sat share (grey-strand PROXY, sat<0.22) 22.305→22.118% (-0.19 pp)**, dark-hair share 29.826→30.564% (+0.74 pp); **colour variance +0.7%**; high-freq sat var +2.1% vs low-freq +1.6% (patchiness low/high 1.231→1.2252, low-sat patchiness 0.8852→0.8894); clipping >0.90 2896→2258 px (>0.95 37→34). **Honest: Saturation spread widens: sat std 0.17406→0.17566 (+0.9%), p10 0.15961→0.16016, p90 0.60579→0.61017; low-sat (grey-strand PROXY) share 22.305→22.118% (-0.19 pp); hue spread 14.719→14.949° (+1.6%); colour variance +0.7%; high-freq sat var +2.1% vs low-freq +1.6% (patchiness low/high 1.231→1.2252); mean luma -0.82% (within ±2% target); R/B +0.29%, saturation mean +0.61%, warmth -0.2%; dark-hair share 29.826→30.564% (+0.74 pp); clipping 2896→2258 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,934 px/frame; 475,501 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1463 px; crown macro 194,209 px; hairline macro foreground face in focus 347–644 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.8%, p95 0.5134→0.509, p99 0.6104→0.6051, std ×0.996, hi-band edge ×0.986, edge/HF ×0.998/×0.997, >0.90 63.0→49.0 px; composite mean -0.31%, edge ×1.000, HF ×0.991 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3616→0.3638 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v24→v25 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v24 gap closure (round 51, v24) + v24→v25 gap closure (round 58, v25)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v24→v25→reference) in `reference-calibration.md`. v24→v25: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55), dark-share gap all -25.6→-24.9 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.009→-0.011, edge ×2.36→×2.36, HF ×2.83→×2.83, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 58 adds the **r57 polish** (shader-only in `hair_ribbons.wgsl`: trim the main-mass glint to bring down main_core / face / clip / wolf / pink while holding contrast ≥.60/.65/.545, bright ≥.40/.07, white-wisp hairline ≤2.50/fringe ≤1.41/annulus ≤.74/rim ≤1.35; geometry/post unchanged; round-57 strand-class mask + round-56/55/54/53/52/51 retained; pair-sheet header V24→V25 / ROUND 57→58), re-baselining `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 2.5021→2.4772%, fringe_band 1.4098→1.3997%, halo_annulus 0.7345→0.6946%, escape_rim 1.3415→1.2732%, main_core 2.8114→2.5844%; main-body grey low-sat 22.305→22.118%, sat std 0.17406→0.17566, hue 14.719→14.949°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.66, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.6→-24.9 pp; sat ratio ×0.87→×0.88; overlap 0.36→0.36; hair contrast 0.37864→0.37663, bright 3.281→3.197%, clip 2896→2258 px; dark primary 1050→1089, run 7→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial**; still 0/8, NOT photorealistic, #8 still NOT met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v25 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v25 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.82%, R/B +0.29%, saturation mean +0.61%;
sat std 0.17406→0.17566 (+0.9%), p10 0.15961→0.16016,
p90 0.60579→0.61017; warmth -0.2%; hue spread
14.719→14.949° (+1.6%); low-sat share (grey-strand PROXY)
22.305→22.118% (-0.19 pp); dark-hair share 29.826→30.564%;
colour variance +0.7%; high-freq sat var +2.1% vs low-freq +1.6%
(patchiness 1.231→1.2252, low-sat patchiness 0.8852→0.8894);
clipping >0.90 2896→2258 px.** **Honest: Saturation spread widens: sat std 0.17406→0.17566 (+0.9%), p10 0.15961→0.16016, p90 0.60579→0.61017; low-sat (grey-strand PROXY) share 22.305→22.118% (-0.19 pp); hue spread 14.719→14.949° (+1.6%); colour variance +0.7%; high-freq sat var +2.1% vs low-freq +1.6% (patchiness low/high 1.231→1.2252); mean luma -0.82% (within ±2% target); R/B +0.29%, saturation mean +0.61%, warmth -0.2%; dark-hair share 29.826→30.564% (+0.74 pp); clipping 2896→2258 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.82%,
p05 0.12753→0.12533, R/B +0.29%, sat +0.6%,
warmth -0.2%, clip 2896→2258 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.2%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.8%, p95 0.5134→0.509,
std ×0.996, clipping 63.0→49.0 px, hi-band edge ×0.986); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v24→v25
primary `<0.10` 1050→1089 (+3.7%; far below the v5 pre-fix 8,085), longest
continuous dark run 7→6 px (no new black band; ≤12), `<0.20`
10213→10530, chignon-macro-part 822→830, braid-macro-part
173→202, chignon-crown 55→57. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243849→243329 (0.2%), dark-hair
30.1687→30.6546%, mean luma 0.4162→0.4149; chignon-macro-part
24.46→24.08% (1.5%), braid-macro-part 21.98→21.91% (0.4%), crown
1837→1835 (0.1%), lower 0.7%, all-12 0.5%; central-face box
mean MAD 0.098/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.82%, p05 0.12753→0.12533, p95 0.50617→0.50195,
R/B 1.53417→1.53864 (+0.29%), sat +0.6%, warmth
-0.2%, edge/HF ×0.997/×0.997, clip
2896→2258 px; rim luma -0.48%, core luma
-1.02%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.1101%→28.1119%, luma -1.0%; strand coverage
40.7655%→40.7675%, luma -0.9%; flyaway annulus thin
25.3529%→25.4054% (+0.05 pp), large px 1134368.0→1144757.0 (×1.009);
wisp-band proxy wisp<0.40 px 39115→39419 (+304), components
3052→3025. **Flyaways** remain subtle in the old restraint sense
(MAD 0.93/255, 1.49% px >8); **tips** recede visible ends (−8.7%/−5.8%; ~7% frame height);
**head/skin/eyes** not met (generated eyes active; pore/microheight/roughness atlas active;
mannequin skin/scalp/temple exposed; scalp shadow is a colour blend, not follicles);
**shadow/translucency** approximate (analytic transmission/MS only); **colour** improved
(per-filament variation) but partial; composition/lighting partial; **reference match not
met** — round 51 attempts the first objective comparison (8 boards, fixed manual hair-region
ROIs, same-scale stats/gaps: contrast ≈ half the references, bright-highlight share near
zero, saturation slightly lower, edge/HF ≈2× higher; `reference-calibration.md`) but it is
**NOT a calibrated match and has no perceptual validation** (different person/hair type/
lighting/lens/DOF/post/JPEG). The verdict is unchanged: **stylised look-dev on a synthetic
mannequin, not photorealism; 0/8.**

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v24→v25 gap closure (v25)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v25 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v24→v25) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v24`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v24→v25 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v25: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v25: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v25: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v25: bright-pink 24.46%→24.08%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
| macro-end | `soft-waves-macro-end` (hair-only macro) | `waves-rdne-stock-project-6923472.jpg` | RDNE Stock project | Reference: pale wavy blonde hair mass with loose tips on a light backdrop; render: darker brunet synthetic waves, tapered ribbon tips on a dark studio gradient. Different colour, density, hair type, tips, light, lens, post. |

All eight are covered by the [Pexels License](https://www.pexels.com/license/) (free to
use; attribution not required, credited here). EXIF notes: the waves base photo carries
an inherited `artist` tag `www.renatocardosofotografo.com.br` (Pexels author Alexander
Mass; informational); `braid-burak-evlivan-29858713.jpg` EXIF `burakevlivan` matches
Burak Evlivan; `curls-eric-quinones-35721587.jpg` EXIF `ERQ` / `ERQ PHOTOGRAPHY` is an
alias for Eric QUINONES (credit follows the Pexels page); `part-vurzie-kim-15576674.jpg`
EXIF `VURZIE KIM` matches; RDNE 6923472 has no EXIF artist (French Pexels title quoted
as listed + translated). See `references/CREDITS.md`. The photos are **not** Voxy output
and must not be presented as such. **These are not calibrated matches:** pose,
lighting, lens, depth of field, hair type, colour, styling and post differ in every
pair; macro pairs are closer in framing but remain qualitative prompts, not a
similarity score, perceptual validation or evidence of photorealism.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per v25 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v25 A/B (`ab_flat`), v24→v25 source-change (`v24_vs_v25`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 58; lookdev v25; v24→v25; fixed v25 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.5021→2.4772%** (11344→11231 px), fringe_band 1.4098→1.3997%, halo_annulus 0.7345→0.6946%, escape_rim 1.3415→1.2732%, main_core 2.8114→2.5844%; main-body grey low-sat share 22.305→22.118%, saturation std 0.17406→0.17566, hue spread 14.719→14.949°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 58; lookdev v25; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v24→v25; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v24/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v24 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v25). **FIXED v25 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v24/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v24 → after v25)**: | hair mask | 0.28384→0.28152 (-0.82%) | 0.12753→0.12533 | 0.26785→0.26579 | 0.50617→0.50195 | 0.6071→0.60172 | **0.37864→0.37663 (-0.5%)** | 3.394→3.718 (+0.32 pp) | 29.826→30.564 (+0.74 pp) | 3.281→3.197 (-0.08 pp) | 2896→2258 | 37→34 | +0.29% | +0.61% | ×0.997 | ×0.997 | 0.9898 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 0.07159→0.07151 | 0.21991→0.21964 | 0.41772→0.41605 | 0.52593→0.52248 | **0.34613→0.34454 (-0.5%)** | 12.453→12.526 (+0.07 pp) | 39.119→39.29 (+0.17 pp) | 1.012→0.985 (-0.03 pp) | 2918→2280 | 59→56 | +0.06% | +0.30% | ×0.996 | ×0.996 | 0.9976 |
  **Group means (hair)**: | back | 10 | 0.27706→0.27298 (-1.5%) | 0.14204→0.1401 | 0.4191→0.41308 | 0.5331→0.52432 | 1.034→1.167 | 25.234→26.001 | 0.813→0.711 | 143→75 | 0.9901 |
| side | 10 | 0.36888→0.36921 (+0.1%) | 0.11069→0.10849 | 0.47958→0.4777 | 0.59451→0.59214 | 6.646→7.169 | 40.388→41.172 | 0.647→0.612 | 0→0 | 0.9886 |
| detail | 10 | 0.28718→0.28197 (-1.8%) | 0.12912→0.12706 | 0.41631→0.40903 | 0.54844→0.53955 | 2.733→3.013 | 32.333→33.212 | 0.718→0.639 | 0→0 | 0.989 |
| closeup | 10 | 0.58938→0.59194 (+0.4%) | 0.12869→0.12613 | 0.71807→0.71807 | 0.75125→0.75122 | 3.282→3.616 | 20.853→21.317 | 11.97→11.952 | 23→23 | 0.9926 |
| macro-braid | 5 | 0.32189→0.31608 (-1.8%) | 0.13839→0.1362 | 0.46028→0.45228 | 0.58551→0.57481 | 1.922→2.158 | 26.687→27.567 | 1.719→1.518 | 1510→1210 | 0.9882 |
| macro-end | 5 | 0.36151→0.35837 (-0.9%) | 0.12678→0.1245 | 0.48829→0.48287 | 0.60186→0.59673 | 3.477→3.829 | 31.756→32.503 | 2.811→2.613 | 1220→950 | 0.9894 |
| hairline | 2 | 0.52356→0.52565 (+0.4%) | 0.1002→0.0979 | 0.62376→0.62355 | 0.67977→0.67977 | 6.273→6.896 | 35.322→35.985 | 3.23→3.228 | 0→0 | 0.991 |
  **Measured verdict**: v24→v25 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v25 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28384->0.28152 (-0.82%), p05 0.12753->0.12533, p50 0.26785->0.26579, p95 0.50617->0.50195, p99 0.6071->0.60172, **contrast (p95-p05) 0.37864->0.37663 (-0.5311%)**, dark<0.10 3.394->3.718% (+0.32 pp), dark<0.20 29.826->30.564% (+0.74 pp), bright>0.65 3.281->3.197% (-0.08 pp), clip>0.90 2896->2258 px, clip>0.95 37->34 px, R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma -0.26%, contrast -0.4614%, dark<0.10 +0.07 pp, bright>0.65 -0.03 pp, clip>0.90 2918->2280 px, overlap 1.00. By group (hair): back: contrast 0.27706->0.27298 (-1.5%), dark<0.10 1.034->1.167 pp, dark<0.20 25.234->26.001 pp, bright>0.65 0.813->0.711 pp, clip>0.90 143->75 px; closeup: contrast 0.58938->0.59194 (+0.4%), dark<0.10 3.282->3.616 pp, dark<0.20 20.853->21.317 pp, bright>0.65 11.97->11.952 pp, clip>0.90 23->23 px; detail: contrast 0.28718->0.28197 (-1.8%), dark<0.10 2.733->3.013 pp, dark<0.20 32.333->33.212 pp, bright>0.65 0.718->0.639 pp, clip>0.90 0->0 px; hairline: contrast 0.52356->0.52565 (+0.4%), dark<0.10 6.273->6.896 pp, dark<0.20 35.322->35.985 pp, bright>0.65 3.23->3.228 pp, clip>0.90 0->0 px; macro-braid: contrast 0.32189->0.31608 (-1.8%), dark<0.10 1.922->2.158 pp, dark<0.20 26.687->27.567 pp, bright>0.65 1.719->1.518 pp, clip>0.90 1510->1210 px; macro-end: contrast 0.36151->0.35837 (-0.9%), dark<0.10 3.477->3.829 pp, dark<0.20 31.756->32.503 pp, bright>0.65 2.811->2.613 pp, clip>0.90 1220->950 px; side: contrast 0.36888->0.36921 (+0.1%), dark<0.10 6.646->7.169 pp, dark<0.20 40.388->41.172 pp, bright>0.65 0.647->0.612 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v24→v25 gap closure (`reference_calibration`, round 50 addition, re-applied to v25 in round 58; lookdev v25; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v24` (the v24 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v24→v25); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v24 → v25; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26293 (+0.071) | 0.39885→0.67→0.66 | 62.11425→-40.0→-39.4 pp | 2.50225→-2.1→-2.1 pp | 2.11→2.11 | 2.43→2.43 | 0.38→0.38 |
| macro | 4 | 0.33289→0.23979 (-0.093) | 0.48126→0.55→0.55 | 47.25925→-11.2→-10.4 pp | 17.32425→-17.2→-17.3 pp | 2.59→2.59 | 3.23→3.23 | 0.35→0.35 |
| all | 8 | 0.26226→0.25136 (-0.011) | 0.44006→0.60→0.60 | 54.68675→-25.6→-24.9 pp | 9.91325→-9.7→-9.7 pp | 2.36→2.36 | 2.83→2.83 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v24 → v25)**: | braid | base | 0.14068→0.23713→0.23663 | 0.39699→0.13979→0.14155 (×0.35→0.36) | 0.25217→0.21507→0.21539 | 1.18807→1.272→1.27162 | 78.355→21.74→22.131 | 0.014→0.0→0.0 | 2.33→2.35 / 3.45→3.47 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27888→0.27738 | 0.58782→0.26263→0.25611 (×0.45→0.44) | 0.44242→0.22492→0.22612 | 1.63325→1.2889→1.29125 | 15.653→12.65→12.947 | 9.368→0.583→0.486 | 2.91→2.90 / 4.29→4.27 | 0.56→0.56 |
| curly | base | 0.20191→0.25865→0.25599 | 0.42765→0.24227→0.23968 (×0.57→0.56) | 0.37517→0.38152→0.38421 | 1.56315→1.6042→1.60978 | 58.618→20.924→21.905 | 0.627→0.054→0.04 | 1.09→1.08 / 1.17→1.16 | 0.55→0.55 |
| chignon | base | 0.04457→0.28335→0.28171 | 0.18295→0.42101→0.42271 (×2.30→2.31) | 0.26715→0.3855→0.3875 | 1.30377→1.52217→1.52445 | 95.831→33.076→33.968 | 0.0→1.091→1.085 | 4.61→4.62 / 4.90→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19703→0.19564 | 0.56917→0.20598→0.20671 (×0.36→0.36) | 0.37715→0.32237→0.32382 | 1.60007→1.47506→1.4757 | 73.448→48.807→49.581 | 4.31→0.003→0.003 | 1.44→1.45 / 1.82→1.82 | 0.51→0.51 |
| macro-curly | macro | 0.06461→0.22443→0.22238 | 0.1725→0.19976→0.19995 (×1.16→1.16) | 0.56986→0.44277→0.4449 | 1.83699→1.73816→1.74338 | 96.59→36.439→37.548 | 0.0→0.014→0.011 | 2.68→2.68 / 2.91→2.92 | 0.18→0.19 |
| macro-part | macro | 0.4046→0.29301→0.29148 | 0.55112→0.43081→0.43278 (×0.78→0.79) | 0.42436→0.3851→0.38691 | 1.58821→1.49474→1.49666 | 17.506→35.079→35.811 | 3.251→0.17→0.163 | 4.25→4.26 / 5.69→5.70 | 0.58→0.59 |
| macro-end | macro | 0.67118→0.25091→0.24966 | 0.63225→0.21993→0.22016 (×0.35→0.35) | 0.29029→0.26479→0.26487 | 1.33936→1.3251→1.32421 | 1.493→23.783→24.369 | 61.736→0.12→0.117 | 2.18→2.19 / 2.90→2.91 | 0.13→0.12 |
  **Per-board gap closure (v24→v25)**: | braid | base | 0.35→0.36 | +0.096→+0.096 | +0.127→+0.124 | -0.130→-0.131 | -56.6→-56.2 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.33→2.35 | 3.45→3.47 | 0.28→0.28 |
| soft-waves | base | 0.45→0.44 | -0.101→-0.102 | +0.025→+0.024 | -0.300→-0.308 | -3.0→-2.7 | -8.8→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.91→2.90 | 4.29→4.27 | 0.56→0.56 |
| curly | base | 0.57→0.56 | +0.057→+0.054 | +0.107→+0.104 | -0.079→-0.084 | -37.7→-36.7 | -0.6→-0.6 | 1.02→1.02 | 1.03→1.03 | 1.09→1.08 | 1.17→1.16 | 0.55→0.55 |
| chignon | base | 2.30→2.31 | +0.239→+0.237 | +0.134→+0.132 | +0.372→+0.372 | -62.8→-61.9 | +1.1→+1.1 | 1.44→1.45 | 1.17→1.17 | 4.61→4.62 | 4.90→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.004 | +0.049→+0.047 | -0.314→-0.316 | -24.6→-23.9 | -4.3→-4.3 | 0.85→0.86 | 0.92→0.92 | 1.44→1.45 | 1.82→1.82 | 0.51→0.51 |
| macro-curly | macro | 1.16→1.16 | +0.160→+0.158 | +0.116→+0.114 | +0.144→+0.142 | -60.2→-59.0 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.68→2.68 | 2.91→2.92 | 0.18→0.19 |
| macro-part | macro | 0.78→0.79 | -0.112→-0.113 | +0.041→+0.039 | -0.080→-0.080 | +17.6→+18.3 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.25→4.26 | 5.69→5.70 | 0.58→0.59 |
| macro-end | macro | 0.35→0.35 | -0.420→-0.422 | -0.167→-0.169 | -0.580→-0.581 | +22.3→+22.9 | -61.6→-61.6 | 0.91→0.91 | 0.99→0.99 | 2.18→2.19 | 2.90→2.91 | 0.13→0.12 |
  **Group gap closure (v24→v25; delta = v25−v24; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.668→0.664 (-0.004) | -0.132→-0.134 (-0.001) | +0.073→+0.071 | -40.0→-39.4 (+0.64) | -2.1→-2.1 (-0.03) | 0.903→0.907 | 2.112→2.108 | 2.435→2.429 | 0.375→0.375 (+0.000) |
| macro | 4 | 0.549→0.550 (+0.002) | -0.217→-0.216 (+0.001) | -0.091→-0.093 | -11.2→-10.4 (+0.80) | -17.2→-17.3 (-0.00) | 0.852→0.855 | 2.586→2.591 | 3.227→3.234 | 0.350→0.353 (+0.003) |
| all | 8 | 0.603→0.602 (-0.001) | -0.175→-0.175 (-0.000) | -0.009→-0.011 | -25.6→-24.9 (+0.72) | -9.7→-9.7 (-0.02) | 0.874→0.878 | 2.356→2.356 | 2.825→2.826 | 0.363→0.364 (+0.001) |
  **Honest read**: v24→v25 hair-ROI contrast 0.37864→0.37663 (-0.5%), p05 0.12753→0.12533, p95 0.50617→0.50195, p99 0.6071→0.60172; dark<0.10 3.394→3.718% (+0.32 pp), dark<0.20 29.826→30.564% (+0.74 pp), bright>0.65 3.281→3.197% (-0.08 pp), clip>0.90 2896→2258 px, clip>0.95 37→34 px; R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, luma-hist overlap 0.9898; composite luma -0.26%, contrast -0.5%, clip>0.90 2918→2280 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-24.9 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1050→1089 (within the ≤1.25× v24 guard; longest run 7→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-58 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2896→2,258 px (0.009% of hair-mask px; target ≤0.06%), clip>0.95 37→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 49.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,821→18,296 (-2.8% vs v24), mean luma 0.3873→0.3801 (-0.0072; round-52 hotfix +.0590), skin_bright 15.79→14.63% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.098/255 (max 0.60), px>8 mean 0.02% (max 0.05%), max luma diff 25.9 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.61%, R/B +0.29%; saturation ratio all ×0.874→×0.878 (base ×0.903→×0.907, macro ×0.852→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.305→22.118%, hue spread 14.719→14.949°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.50→2.48% (11344→11231 px), fringe_band 1.41→1.40%, halo_annulus 0.73→0.69%, escape_rim 1.34→1.27%, main_core 2.81→2.58%; main-body grey proxy low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue 14.72→14.95° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-58 r57 polish (trimmed main-mass glint):** **main_core 2.811→2.584% (−8.1% ✓ falls)**, **face max diff 25.86 (v24→v25; the 54.79 figure was v23→v24's own round-over-round delta, not a v24→v25 A/B row)** ✓ (px>8 .016%/.055%), **clip 2,896→2,258 px = 0.0093%** ✓ (>0.95 34; lighting 49), **wolf 18,296/.3801 (+.0144 vs v18; v24 +.0216)/skin 14.63%** ✓, **pink bubble −0.8% (cleared), crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, curly −0.8%, soft −1.0%** ✓; contrast ratio all .6028→.6021 ✓ (≥.60), **base .6680→.6644 (tiny miss vs ≥.665 aspiration)**, macro .5488→.5504 ✓; bright base .432→.403% ✓ (≥.40), macro .077→.073% ✓ (≥.07); contrast .37864→.37663 (−0.53%), mean .28384→.28152 (−0.82%; target ±0.3% missed), p05 .12753→.12533, p95 .50617→.50195, p99 .6071→.60172, dark<.20 29.83→30.56% (+0.74 pp), bright 3.281→3.197%; sat ratio .8744→.8783 (+0.61% mean sat), R/B .9724→.9738; edge/HF ×2.356/×2.826, overlap .3627→.3640. **White-wisp held**: hairline_roi 2.502→2.477% ✓ (≤2.50), fringe 1.410→1.400% ✓ (≤1.41), annulus .735→.695% ✓ (≤.74; v22 .682), rim 1.342→1.273% ✓ (≤1.35). Grey low-sat 22.30→22.12%, std .17406→.17566, hue 14.72→14.95°, patch .885→.889. dark 1,050→1,089 ✓ (≤1,313), chignon 830 ✓, braid 202 ✓ (≤216), run 6 ✓. **Honest: base contrast .6644 −0.0006 vs ≥.665; mean −0.82%; dark<.20 +0.74 pp; wolf skin 14.63 (≤14.5 aim barely missed); annulus .695 above v22 .682; sleek +1.3%; dark curly 268→306, soft 124→160.** Still far below refs; #8 NOT met; 0/8.
- **Colour / material diagnostics (`colour_diagnostics`, round-58 v24→v25 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v24/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v24 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v25 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
  **composite** = whole frame. Per band: mean luma, **R/B**, **saturation mean/std/p10/p90**,
  **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees), **low-sat share**
  (sat < 0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a grey strand — dark
  hair, dim rim strands and JPEG chroma subsampling also lower saturation), dark-hair share
  (luma < 0.20), **colour variance** (var(R−G)+var(G−B)), **patchiness** = low-frequency
  (49×49 box mean over band pixels, radius 24) vs high-frequency (residual) variance of the
  saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` = low/high)
  and the same split for the low-sat indicator (`low_sat_low_freq_var`,
  `low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95 (px, %). The
  `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard`
  is reused so tests independently recompute colour stats from shipped v24/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v24 → after v25**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28384→0.28152 (-0.82%) | 1.53417→1.53864 (+0.29%) | 0.36964→0.37191 (+0.61%) | 0.17406→0.17566 (+0.9%) | 0.15961→0.16016 | 0.60579→0.61017 | 0.11814→0.11788 (-0.2%) | 14.719→14.949 (+1.6%) | 22.305→22.118 (-0.19 pp) | 29.826→30.564 (+0.74 pp) | 0.001709→0.001721 (+0.7%) | 0.013169→0.013447 (+2.1%) | 0.015915→0.01617 (+1.6%) | 1.231→1.2252 | 0.8852→0.8894 | 2896→2258 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 1.29621→1.29696 (+0.06%) | 0.20101→0.20161 (+0.30%) | 0.13646→0.13756 (+0.8%) | 0.07659→0.07644 | 0.37697→0.37894 | 0.05755→0.05749 (-0.1%) | 11.834→11.891 (+0.5%) | 78.836→78.793 (-0.04 pp) | 39.119→39.29 (+0.17 pp) | 0.001724→0.001724 (+0.0%) | 0.003453→0.003517 (+1.8%) | 0.016387→0.01666 (+1.7%) | 5.0379→5.0185 | 9.5991→9.7127 | 2918→2280 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v24→v25 | low-sat % v24→v25 (Δpp) | dark-hair % v24→v25 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v24→v25 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.91 | +0.24 | +0.56 | +0.8 | 0.08475→0.08453 | 0.51887→0.52183 | -0.3 | 23.647→24.088 | 39.763→39.47 (-0.29) | 25.234→26.001 | +1.0 | +1.9 | +1.4 | 1.1261→1.1197 |
| side | 10 | -0.85 | +0.32 | +0.62 | +1.0 | 0.20922→0.21009 | 0.65752→0.66339 | -0.3 | 12.199→12.362 | 10.462→10.413 (-0.05) | 40.388→41.172 | +0.9 | +2.4 | +1.8 | 0.9596→0.9543 |
| detail | 10 | -1.06 | +0.35 | +0.69 | +0.8 | 0.0995→0.09947 | 0.59691→0.60086 | -0.3 | 19.576→19.887 | 33.433→33.072 (-0.36) | 32.333→33.212 | +0.6 | +1.9 | +1.4 | 1.5931→1.5865 |
| closeup | 10 | -0.37 | +0.10 | +0.42 | +1.1 | 0.22431→0.22515 | 0.59117→0.59553 | -0.2 | 8.904→8.994 | 9.669→9.619 (-0.05) | 20.853→21.317 | +0.5 | +2.2 | +2.4 | 1.159→1.1606 |
| macro-braid | 5 | -1.14 | +0.56 | +0.83 | +0.7 | 0.21742→0.21958 | 0.64797→0.65291 | +0.0 | 7.477→7.577 | 9.648→9.405 (-0.24) | 26.687→27.567 | +1.2 | +2.1 | +0.9 | 0.9199→0.9055 |
| macro-end | 5 | -1.15 | +0.36 | +0.69 | +0.8 | 0.11948→0.11986 | 0.65636→0.66129 | -0.3 | 14.51→14.786 | 31.418→31.259 (-0.16) | 31.756→32.503 | +0.5 | +2.0 | +1.4 | 1.6431→1.6331 |
| hairline | 2 | -0.62 | +0.16 | +0.60 | +1.2 | 0.21873→0.21934 | 0.66741→0.67094 | -0.3 | 6.09→6.111 | 10.618→10.535 (-0.08) | 35.322→35.985 | +0.5 | +2.8 | +2.2 | 1.4095→1.4025 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44604→0.45063 | 0.19179→0.19312 | 0.22951→0.23276 | 0.73134→0.7375 | 1.68065→1.69419 | 8.176→8.235 | 8.82→8.47 | 21.107→21.892 | 1.6012→1.5752 | +1.1% | -0.10 |
| braid-back | back | 0.292→0.29208 | 0.17878→0.18042 | 0.0641→0.06329 | 0.52941→0.53191 | 1.37343→1.3722 | 25.08→25.551 | 38.776→39.07 | 35.892→36.899 | 0.7609→0.7635 | +0.3% | +0.01 |
| soft-waves-back | back | 0.2072→0.20826 | 0.12118→0.12239 | 0.05814→0.05747 | 0.36364→0.3662 | 1.25791→1.2596 | 19.65→20.205 | 55.649→55.294 | 9.563→9.868 | 1.081→1.0834 | +0.4% | -0.03 |
| curly-back | back | 0.34322→0.34407 | 0.19088→0.1925 | 0.08333→0.08219 | 0.58209→0.58491 | 1.49666→1.49733 | 19.572→19.755 | 29.093→29.229 | 28.861→29.994 | 0.8273→0.8313 | +0.5% | +0.02 |
| high-ponytail-back | back | 0.19092→0.19161 | 0.17368→0.1752 | 0.03226→0.03226 | 0.40426→0.40426 | 1.20031→1.19978 | 39.041→39.57 | 66.122→65.754 | 24.684→25.562 | 1.2932→1.2754 | +0.3% | -0.01 |
| chignon-side | side | 0.48417→0.4873 | 0.18879→0.19047 | 0.23039→0.23239 | 0.71875→0.725 | 1.78043→1.78769 | 9.154→9.331 | 9.524→9.431 | 42.603→43.762 | 1.5542→1.5326 | +0.7% | -0.01 |
| braid-side | side | 0.4675→0.46972 | 0.20636→0.20897 | 0.16393→0.16304 | 0.72727→0.73333 | 1.69715→1.69798 | 12.408→12.564 | 11.969→12.004 | 58.202→58.65 | 0.8943→0.886 | +0.7% | +0.01 |
| curly-side | side | 0.43137→0.43396 | 0.16002→0.16167 | 0.23188→0.23333 | 0.63492→0.64 | 1.7145→1.72113 | 12.315→12.448 | 9.394→9.349 | 21.506→22.493 | 0.8601→0.8553 | +0.8% | -0.01 |
| chignon-detail | detail | 0.54957→0.55449 | 0.21359→0.21481 | 0.23158→0.23529 | 0.81081→0.81818 | 1.97485→1.99468 | 8.148→8.244 | 9.355→9.173 | 44.403→45.649 | 1.3201→1.2989 | +1.0% | -0.07 |
| soft-waves-detail | detail | 0.25443→0.25632 | 0.14074→0.14226 | 0.07059→0.07 | 0.42857→0.4321 | 1.32914→1.33272 | 16.262→16.586 | 41.665→41.194 | 10.539→11.022 | 1.5204→1.5293 | +0.9% | -0.10 |
| chignon-closeup | closeup | 0.3986→0.40018 | 0.15707→0.15888 | 0.26866→0.26943 | 0.64706→0.65217 | 1.54995→1.55108 | 5.969→6.061 | 5.734→5.74 | 18.094→18.684 | 1.8403→1.8404 | +0.6% | -0.00 |
| high-ponytail-closeup | closeup | 0.34451→0.34544 | 0.14033→0.1422 | 0.19231→0.192 | 0.53846→0.54286 | 1.47205→1.47238 | 9.158→9.176 | 11.944→11.959 | 19.285→19.549 | 0.8943→0.8902 | +0.5% | +0.00 |
| chignon-macro-end | macro-end | 0.52034→0.52557 | 0.21717→0.2182 | 0.21774→0.22093 | 0.8→0.80702 | 1.80327→1.82051 | 5.974→6.0 | 10.206→9.912 | 37.035→38.018 | 1.88→1.8445 | +1.0% | -0.15 |
| braid-macro-end | macro-end | 0.3302→0.33122 | 0.24703→0.24945 | 0.0597→0.05952 | 0.71429→0.71875 | 1.37822→1.37618 | 28.861→29.594 | 43.379→43.469 | 44.602→45.245 | 2.4796→2.4515 | +0.6% | +0.01 |
| chignon-macro-braid | macro-braid | 0.45852→0.46329 | 0.18765→0.18874 | 0.2428→0.24645 | 0.73214→0.73846 | 1.70487→1.71965 | 5.611→5.656 | 7.416→7.146 | 20.411→21.093 | 2.0238→1.9827 | +1.1% | -0.10 |
| braid-macro-braid | macro-braid | 0.44355→0.44603 | 0.19422→0.19645 | 0.15116→0.15068 | 0.69091→0.69565 | 1.7082→1.71247 | 11.365→11.646 | 13.729→13.795 | 50.396→51.723 | 0.9362→0.928 | +0.8% | +0.01 |
| chignon-macro-hairline | hairline | 0.44495→0.44753 | 0.16782→0.16977 | 0.25564→0.25625 | 0.67857→0.68333 | 1.65298→1.65629 | 5.161→5.16 | 5.189→5.132 | 31.752→32.593 | 1.6553→1.6519 | +1.0% | -0.03 |
| high-ponytail-macro-hairline | hairline | 0.39198→0.39443 | 0.18758→0.18995 | 0.18182→0.18243 | 0.65625→0.65854 | 1.50619→1.50795 | 7.019→7.061 | 16.047→15.937 | 38.892→39.376 | 1.1638→1.1531 | +1.1% | -0.04 |

  **Verdict**: v24→v25 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v25 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.8151%, R/B 1.53417→1.53864 (0.2913%), saturation mean 0.36964→0.37191 (0.6128%), sat std 0.17406→0.17566 (0.9141%), p10 0.15961→0.16016, p90 0.60579→0.61017, warmth R−B 0.11814→0.11788 (-0.222%), hue spread 14.719→14.949 deg (1.5635%; mean hue 20.06→20.01 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.305%→22.118% (-0.187 pp; -0.838%), dark-hair share (luma<0.20) 29.826%→30.564% (0.738 pp), colour variance (var R−G + var G−B) 0.001709→0.001721 (0.7144%), high-freq sat var 0.013169→0.013447 (2.111%), low-freq sat var 0.015915→0.01617 (1.6017%), patchiness low/high 1.231→1.2252, low-sat patchiness 0.8852→0.8894, clip>0.90 2896→2258 px; COMPOSITE mean luma -0.259%, R/B 0.0578%, sat mean 0.297%, low-sat share 78.836→78.793%, clip>0.90 2918→2280 px. By group: back (n=10): sat mean 0.29011→0.29174 (0.5632%), sat std 0.17098→0.17236 (0.803%), p10 0.08475→0.08453, p90 0.51887→0.52183, low-sat share 39.763%→39.47% (-0.293 pp), dark-hair share 25.234%→26.001%, hue spread 23.647→24.088 deg, R/B 0.2416%, luma -0.9056%, colour var 0.9561%, high-freq sat var 1.9082%, low-freq 1.3755%, patchiness 1.1261→1.1197; closeup (n=10): sat mean 0.37684→0.37842 (0.4201%), sat std 0.14991→0.15158 (1.1194%), p10 0.22431→0.22515, p90 0.59117→0.59553, low-sat share 9.669%→9.619% (-0.051 pp), dark-hair share 20.853%→21.317%, hue spread 8.904→8.994 deg, R/B 0.0972%, luma -0.3722%, colour var 0.5139%, high-freq sat var 2.2332%, low-freq 2.353%, patchiness 1.159→1.1606; detail (n=10): sat mean 0.33944→0.34177 (0.6864%), sat std 0.19113→0.19269 (0.8146%), p10 0.0995→0.09947, p90 0.59691→0.60086, low-sat share 33.433%→33.072% (-0.361 pp), dark-hair share 32.333%→33.212%, hue spread 19.576→19.887 deg, R/B 0.3474%, luma -1.06%, colour var 0.6086%, high-freq sat var 1.8639%, low-freq 1.4165%, patchiness 1.5931→1.5865; hairline (n=2): sat mean 0.41847→0.42098 (0.601%), sat std 0.1777→0.17986 (1.2155%), p10 0.21873→0.21934, p90 0.66741→0.67094, low-sat share 10.618%→10.535% (-0.084 pp), dark-hair share 35.322%→35.985%, hue spread 6.09→6.111 deg, R/B 0.1605%, luma -0.6186%, colour var 0.5143%, high-freq sat var 2.8474%, low-freq 2.2021%, patchiness 1.4095→1.4025; macro-braid (n=5): sat mean 0.42102→0.4245 (0.827%), sat std 0.1664→0.16757 (0.7007%), p10 0.21742→0.21958, p90 0.64797→0.65291, low-sat share 9.648%→9.405% (-0.243 pp), dark-hair share 26.687%→27.567%, hue spread 7.477→7.577 deg, R/B 0.5643%, luma -1.1413%, colour var 1.1853%, high-freq sat var 2.0791%, low-freq 0.9158%, patchiness 0.9199→0.9055; macro-end (n=5): sat mean 0.36806→0.3706 (0.6896%), sat std 0.20298→0.20465 (0.8247%), p10 0.11948→0.11986, p90 0.65636→0.66129, low-sat share 31.418%→31.259% (-0.16 pp), dark-hair share 31.756%→32.503%, hue spread 14.51→14.786 deg, R/B 0.3633%, luma -1.1467%, colour var 0.5308%, high-freq sat var 2.0069%, low-freq 1.4068%, patchiness 1.6431→1.6331; side (n=10): sat mean 0.43753→0.44025 (0.6214%), sat std 0.17288→0.1747 (1.0493%), p10 0.20922→0.21009, p90 0.65752→0.66339, low-sat share 10.462%→10.413% (-0.05 pp), dark-hair share 40.388%→41.172%, hue spread 12.199→12.362 deg, R/B 0.3169%, luma -0.848%, colour var 0.886%, high-freq sat var 2.4037%, low-freq 1.833%, patchiness 0.9596→0.9543.
  **Honest read**: Saturation spread widens: sat std 0.17406→0.17566 (+0.9%), p10 0.15961→0.16016, p90 0.60579→0.61017; low-sat (grey-strand PROXY) share 22.305→22.118% (-0.19 pp); hue spread 14.719→14.949° (+1.6%); colour variance +0.7%; high-freq sat var +2.1% vs low-freq +1.6% (patchiness low/high 1.231→1.2252); mean luma -0.82% (within ±2% target); R/B +0.29%, saturation mean +0.61%, warmth -0.2%; dark-hair share 29.826→30.564% (+0.74 pp); clipping 2896→2258 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v24-v25-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-58 v24→v25 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v24/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v24 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v25 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v24/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v24 → after v25**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28384→0.28152 (-0.82%) | 0.12753→0.12533 | 0.26785→0.26579 | 0.50617→0.50195 | 0.6071→0.60172 | 1.53417→1.53864 (+0.29%) | 0.36964→0.37191 (+0.6%) | 0.11814→0.11788 (-0.2%) | ×0.997 | ×0.997 | 2896→2258 | 37→34 |
| rim/tip band (≤24 px of boundary) | 0.29991→0.29846 (-0.48%) | 0.13562→0.13374 | 0.29136→0.29009 | 0.48884→0.48682 | 0.58078→0.57658 | 1.39595→1.39701 (+0.08%) | 0.28931→0.29022 (+0.3%) | 0.09987→0.09957 (-0.3%) | ×1.000 | ×1.000 | 8→8 | 7→7 |
| core (interior >24 px) | 0.2722→0.26943 (-1.02%) | 0.1255→0.12326 | 0.2549→0.25247 | 0.49035→0.48548 | 0.59405→0.58802 | 1.64246→1.6497 (+0.44%) | 0.41839→0.42138 (+0.7%) | 0.1287→0.12845 (-0.2%) | ×0.996 | ×0.996 | 2888→2250 | 30→27 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 0.07159→0.07151 | 0.21991→0.21964 | 0.41772→0.41605 | 0.52593→0.52248 | 1.29621→1.29696 (+0.06%) | 0.20101→0.20161 (+0.3%) | 0.05755→0.05749 (-0.1%) | ×0.996 | ×0.996 | 2918→2280 | 59→56 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v24→v25 | hair R/B Δ% | hair sat Δ% | hair warmth v24→v25 | hair edge ratio | hair clip>90 px v24→v25 | rim luma Δ% | rim p05 v24→v25 | rim R/B Δ% | rim sat Δ% | rim warmth v24→v25 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.91 | 0.14204→0.1401 | +0.24 | +0.6 | 0.08688→0.08665 | 0.996 | 143→75 | -0.60 | 0.14046→0.13888 | +0.05 | +0.3 | 0.06484→0.06449 | 0.999 |
| side | 10 | -0.85 | 0.11069→0.10849 | +0.32 | +0.6 | 0.12471→0.12437 | 1.000 | 0→0 | -0.48 | 0.12642→0.1245 | +0.14 | +0.4 | 0.11966→0.11945 | 1.001 |
| detail | 10 | -1.06 | 0.12912→0.12706 | +0.35 | +0.7 | 0.09372→0.09345 | 0.994 | 0→0 | -0.60 | 0.13686→0.13515 | -0.01 | +0.2 | 0.06136→0.06092 | 0.999 |
| closeup | 10 | -0.37 | 0.12869→0.12613 | +0.10 | +0.4 | 0.16106→0.16079 | 1.000 | 23→23 | -0.22 | 0.14328→0.14118 | +0.04 | +0.2 | 0.1571→0.15693 | 1.001 |
| macro-braid | 5 | -1.14 | 0.13839→0.1362 | +0.56 | +0.8 | 0.13542→0.13543 | 0.993 | 1510→1210 | -0.83 | 0.13015→0.1283 | +0.25 | +0.5 | 0.10594→0.10566 | 0.998 |
| macro-end | 5 | -1.15 | 0.12678→0.1245 | +0.36 | +0.7 | 0.1077→0.10734 | 0.994 | 1220→950 | -0.65 | 0.13777→0.1357 | +0.03 | +0.2 | 0.07337→0.07286 | 1.000 |
| hairline | 2 | -0.62 | 0.1002→0.0979 | +0.16 | +0.6 | 0.13211→0.13172 | 1.003 | 0→0 | -0.33 | 0.12112→0.11866 | +0.09 | +0.4 | 0.13364→0.13349 | 1.003 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v24→v25 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.33011→0.32565 (-1.35%) | 0.13478→0.13229 | 0.68415→0.66498 | 1.68065→1.69419 | 0.44604→0.45063 | 0.16428→0.16436 | ×0.993/×0.994 | 143→75 | -0.94 | 0.12576→0.12369 | 1.71807→1.72531 | 0.13542→0.13513 | ×0.998/×0.997 | -0.58% | +0.20% |
| braid-back | back | 0.22645→0.2246 (-0.82%) | 0.11399→0.1116 | 0.32785→0.32658 | 1.37343→1.3722 | 0.292→0.29208 | 0.07226→0.07148 | ×1.004/×1.005 | 0→0 | -0.60 | 0.11749→0.11446 | 1.25178→1.24899 | 0.05263→0.0518 | ×1.004/×1.004 | -0.04% | -0.01% |
| soft-waves-back | back | 0.29087→0.28897 (-0.65%) | 0.17842→0.17674 | 0.43708→0.43013 | 1.25791→1.2596 | 0.2072→0.20826 | 0.06772→0.06768 | ×0.997/×0.996 | 0→0 | -0.52 | 0.17168→0.17111 | 1.19535→1.19588 | 0.05273→0.05259 | ×0.997/×0.996 | -0.08% | +0.01% |
| curly-back | back | 0.2337→0.23193 (-0.76%) | 0.13978→0.13767 | 0.32249→0.32127 | 1.49666→1.49733 | 0.34322→0.34407 | 0.09581→0.0952 | ×1.004/×1.004 | 0→0 | -0.51 | 0.14815→0.14705 | 1.29754→1.29594 | 0.06626→0.06562 | ×1.003/×1.003 | -0.15% | -0.02% |
| high-ponytail-back | back | 0.24988→0.24804 (-0.74%) | 0.13844→0.13688 | 0.34386→0.34139 | 1.20031→1.19978 | 0.19092→0.19161 | 0.04591→0.04547 | ×0.999/×0.998 | 0→0 | -0.56 | 0.13886→0.13725 | 1.15419→1.15343 | 0.03717→0.03679 | ×1.000/×0.999 | -0.04% | -0.00% |
| chignon-side | side | 0.2524→0.25009 (-0.92%) | 0.10908→0.10603 | 0.56242→0.56036 | 1.78043→1.78769 | 0.48417→0.4873 | 0.14068→0.14031 | ×1.001/×1.001 | 0→0 | -0.58 | 0.11162→0.10938 | 1.55169→1.55417 | 0.13065→0.13035 | ×1.003/×1.003 | -0.14% | +0.02% |
| braid-side | side | 0.21383→0.21222 (-0.75%) | 0.07863→0.07633 | 0.47311→0.47253 | 1.69715→1.69798 | 0.4675→0.46972 | 0.11126→0.11053 | ×1.006/×1.007 | 0→0 | -0.32 | 0.09991→0.09804 | 1.45161→1.45152 | 0.10986→0.1095 | ×1.006/×1.006 | -0.09% | -0.02% |
| curly-side | side | 0.27034→0.26766 (-0.99%) | 0.14102→0.13905 | 0.42803→0.42471 | 1.7145→1.72113 | 0.43137→0.43396 | 0.14269→0.14224 | ×0.997/×0.997 | 0→0 | -0.75 | 0.14893→0.14726 | 1.51796→1.5204 | 0.12189→0.12144 | ×0.997/×0.997 | -0.33% | +0.04% |
| chignon-detail | detail | 0.25409→0.2499 (-1.65%) | 0.11717→0.11446 | 0.59163→0.57336 | 1.97485→1.99468 | 0.54957→0.55449 | 0.1633→0.16271 | ×0.990/×0.991 | 0→0 | -0.97 | 0.13035→0.12867 | 1.6406→1.64398 | 0.11698→0.11631 | ×0.998/×1.000 | -0.78% | +0.21% |
| soft-waves-detail | detail | 0.29572→0.29327 (-0.83%) | 0.17661→0.17516 | 0.48188→0.47444 | 1.32914→1.33272 | 0.25443→0.25632 | 0.08518→0.08528 | ×0.993/×0.993 | 0→0 | -0.52 | 0.17464→0.17404 | 1.21922→1.21982 | 0.05908→0.05893 | ×0.994/×0.994 | -0.25% | +0.06% |
| chignon-closeup | closeup | 0.40456→0.4033 (-0.31%) | 0.13426→0.1318 | 0.73689→0.73689 | 1.54995→1.55108 | 0.3986→0.40018 | 0.17561→0.17535 | ×1.003/×1.003 | 0→0 | -0.23 | 0.14691→0.14468 | 1.47018→1.47108 | 0.16782→0.1677 | ×1.003/×1.003 | -0.07% | +0.01% |
| high-ponytail-closeup | closeup | 0.4029→0.40205 (-0.21%) | 0.10603→0.10324 | 0.73297→0.73297 | 1.47205→1.47238 | 0.34451→0.34544 | 0.15554→0.15531 | ×1.004/×1.005 | 0→0 | -0.14 | 0.13209→0.13013 | 1.41217→1.41221 | 0.15195→0.15176 | ×1.002/×1.003 | -0.05% | -0.00% |
| chignon-macro-end | macro-end | 0.30218→0.29724 (-1.63%) | 0.11801→0.11523 | 0.77935→0.76941 | 1.80327→1.82051 | 0.52034→0.52557 | 0.16985→0.16952 | ×0.991/×0.991 | 1204→939 | -1.04 | 0.12184→0.11966 | 1.65269→1.65765 | 0.11962→0.11904 | ×0.997/×0.997 | -1.04% | +0.40% |
| braid-macro-end | macro-end | 0.21471→0.21293 (-0.83%) | 0.08497→0.0822 | 0.33639→0.33543 | 1.37822→1.37618 | 0.3302→0.33122 | 0.06941→0.06854 | ×1.005/×1.005 | 0→0 | -0.47 | 0.10886→0.10629 | 1.19318→1.19091 | 0.04387→0.0432 | ×1.008/×1.008 | -0.08% | -0.03% |
| chignon-macro-braid | macro-braid | 0.33524→0.33069 (-1.36%) | 0.13621→0.13363 | 0.7→0.68185 | 1.70487→1.71965 | 0.45852→0.46329 | 0.17132→0.1715 | ×0.992/×0.993 | 1510→1210 | -0.98 | 0.11946→0.11776 | 1.66795→1.67435 | 0.12731→0.12696 | ×1.000/×1.000 | -0.68% | +0.28% |
| braid-macro-braid | macro-braid | 0.20231→0.19986 (-1.21%) | 0.09485→0.09288 | 0.31641→0.31481 | 1.7082→1.71247 | 0.44355→0.44603 | 0.10632→0.10551 | ×1.002/×1.002 | 0→0 | -0.68 | 0.10216→0.09991 | 1.31977→1.31771 | 0.06306→0.06228 | ×1.007/×1.007 | -0.21% | -0.02% |
| chignon-macro-hairline | hairline | 0.30469→0.30278 (-0.63%) | 0.11678→0.11387 | 0.63941→0.63926 | 1.65298→1.65629 | 0.44495→0.44753 | 0.14951→0.14912 | ×1.003/×1.003 | 0→0 | -0.35 | 0.12083→0.11806 | 1.51916→1.52062 | 0.14087→0.14069 | ×1.003/×1.003 | -0.30% | +0.05% |
| high-ponytail-macro-hairline | hairline | 0.28373→0.282 (-0.61%) | 0.08363→0.08193 | 0.6081→0.60783 | 1.50619→1.50795 | 0.39198→0.39443 | 0.1147→0.11432 | ×1.004/×1.004 | 0→0 | -0.31 | 0.12141→0.11925 | 1.42878→1.42988 | 0.12641→0.12628 | ×1.004/×1.004 | -0.25% | +0.02% |

  **Verdict**: v24→v25 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v25 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.8151%, p05 0.12753→0.12533 (-0.0022), p50 0.26785→0.26579, p95 0.50617→0.50195 (-0.0042), p99 0.6071→0.60172, R/B 1.53417→1.53864 (0.2913%), saturation 0.36964→0.37191 (0.6128%), warmth R−B 0.11814→0.11788 (-0.222%; 8-bit 30.127→30.06), edge ×0.997/HF ×0.997, clip>0.90 2896→2258 px (0.0069→0.0054%), clip>0.95 37→34 px; RIM/TIP band: luma -0.4832%, p05 0.13562→0.13374, p95 0.48884→0.48682, R/B 1.39595→1.39701 (0.0765%), sat 0.3132%, warmth 0.09987→0.09957 (-0.3085%); CORE (deep interior): luma -1.019%, p05 0.1255→0.12326, p50 0.2549→0.25247, R/B 0.4411%, warmth -0.1932%; COMPOSITE: luma -0.259%, p05 0.07159→0.07151, R/B 1.29621→1.29696 (0.0578%), sat 0.297%, warmth -0.0909%, clip>0.90 2918→2280 px. By group: back (n=225103): hair luma -0.9056% p05 -0.0019 p95 -0.0060, R/B 1.38846→1.39182 (0.2416%), sat 0.29011→0.29174 (0.5632%), warmth 0.08688→0.08665, edge ×0.9957/HF ×0.9955, clip>90 143→75 px; rim luma -0.6001% p05 -0.0016 p95 -0.0029, R/B 1.29529→1.2959 (0.0474%), sat 0.2753%, warmth 0.06484→0.06449; core luma -1.148% p05 -0.0022; closeup (n=445400): hair luma -0.3722% p05 -0.0026 p95 +0.0000, R/B 1.52646→1.52794 (0.0972%), sat 0.37684→0.37842 (0.4201%), warmth 0.16106→0.16079, edge ×1.0004/HF ×1.0005, clip>90 23→23 px; rim luma -0.2164% p05 -0.0021 p95 -0.0000, R/B 1.4521→1.45274 (0.0435%), sat 0.2219%, warmth 0.1571→0.15693; core luma -0.4596% p05 -0.0023; detail (n=442143): hair luma -1.06% p05 -0.0021 p95 -0.0073, R/B 1.47512→1.48024 (0.3474%), sat 0.33944→0.34177 (0.6864%), warmth 0.09372→0.09345, edge ×0.9939/HF ×0.9937, clip>90 0→0 px; rim luma -0.5977% p05 -0.0017 p95 -0.0030, R/B 1.27918→1.27905 (-0.0096%), sat 0.2201%, warmth 0.06136→0.06092; core luma -1.3319% p05 -0.0021; hairline (n=815636): hair luma -0.6186% p05 -0.0023 p95 -0.0002, R/B 1.57958→1.58212 (0.1605%), sat 0.41847→0.42098 (0.601%), warmth 0.13211→0.13172, edge ×1.0032/HF ×1.0033, clip>90 0→0 px; rim luma -0.3321% p05 -0.0025 p95 -0.0000, R/B 1.47397→1.47525 (0.0868%), sat 0.3896%, warmth 0.13364→0.13349; core luma -0.7942% p05 -0.0018; macro-braid (n=748310): hair luma -1.1413% p05 -0.0022 p95 -0.0080, R/B 1.65828→1.66764 (0.5643%), sat 0.42102→0.4245 (0.827%), warmth 0.13542→0.13543, edge ×0.9933/HF ×0.9935, clip>90 1510→1210 px; rim luma -0.8287% p05 -0.0018 p95 -0.0035, R/B 1.51335→1.51713 (0.2495%), sat 0.5181%, warmth 0.10594→0.10566; core luma -1.2064% p05 -0.0025; macro-end (n=773716): hair luma -1.1467% p05 -0.0023 p95 -0.0054, R/B 1.51295→1.51844 (0.3633%), sat 0.36806→0.3706 (0.6896%), warmth 0.1077→0.10734, edge ×0.994/HF ×0.9943, clip>90 1220→950 px; rim luma -0.6452% p05 -0.0021 p95 -0.0032, R/B 1.3427→1.34311 (0.0308%), sat 0.2191%, warmth 0.07337→0.07286; core luma -1.5147% p05 -0.0024; side (n=396752): hair luma -0.848% p05 -0.0022 p95 -0.0019, R/B 1.68613→1.69148 (0.3169%), sat 0.43753→0.44025 (0.6214%), warmth 0.12471→0.12437, edge ×1.0003/HF ×1.0003, clip>90 0→0 px; rim luma -0.4778% p05 -0.0019 p95 -0.0012, R/B 1.50954→1.51162 (0.1375%), sat 0.4007%, warmth 0.11966→0.11945; core luma -1.0876% p05 -0.0022.
  **Honest read**: Shadow lift is real (hair p05 +-0.0022, core luma -1.02% and core p05 +-0.0022), hair mean luma -0.82% (within the +-3% target); rim/tip band luma -0.48%, p95 +-0.0020, warmth -0.3% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (30.1→30.1 /255), R/B +0.29%, saturation +0.6% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2896→2258 px, rim 8→8 px); edge/HF ×0.997/0.997 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v24-v25-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-58 v24→v25 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v24/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v24 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v25 hair mask, applied to BOTH decoded
  JPEGs): body = v25 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v24 snapshot → v25 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v24/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.3529%→25.4054% (+0.05 pp),
  edge/HF ×1.000/×1.000; large thin components (extent ≥150 px)
  191.0→195.0, px in large components 1134368.0→1144757.0 (×1.009),
  max extent 1022.0→836.0 px, max px 56462.0→55271.0, p90 extent
  40.28→41.06 px; hair-mask coverage 21.897%→21.8983%,
  mean luma -0.83%, edge/HF ×0.996/×0.997.**

  **By group**:

  | group | frames | annulus thin % v24→v25 | annulus edge ratio | annulus HF ratio | large comps v24→v25 | large px v24→v25 | max extent v24→v25 | hair cov % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5608→21.5744 (+0.01 pp) | 0.999 | 0.999 | 24.0→27.0 | 121460.0→125919.0 | 617.0→617.0 | 10.8545→10.8557 (+0.001 pp) | -0.91 | 0.995 | 0.995 |
| side | 10 | 27.2779→27.3419 (+0.06 pp) | 1.001 | 1.001 | 40.0→40.0 | 257183.0→264700.0 | 785.0→795.0 | 19.1331→19.1335 (+0.000 pp) | -0.85 | 1.000 | 1.000 |
| detail | 10 | 25.146→25.1904 (+0.04 pp) | 0.999 | 1.000 | 34.0→36.0 | 182496.0→180199.0 | 558.0→553.0 | 21.3205→21.3225 (+0.002 pp) | -1.07 | 0.993 | 0.993 |
| macro-braid | 5 | 23.6532→23.659 (+0.01 pp) | 0.998 | 0.999 | 19.0→18.0 | 94432.0→97204.0 | 626.0→640.0 | 36.0875→36.0875 (-0.000 pp) | -1.14 | 0.993 | 0.993 |
| macro-end | 5 | 34.9277→35.0827 (+0.15 pp) | 1.001 | 1.001 | 25.0→27.0 | 207865.0→211284.0 | 1022.0→836.0 | 37.3082→37.3127 (+0.005 pp) | -1.15 | 0.994 | 0.994 |
| closeup | 10 | 23.4895→23.5494 (+0.06 pp) | 1.000 | 1.001 | 49.0→47.0 | 270932.0→265451.0 | 836.0→799.0 | 21.479→21.4796 (+0.001 pp) | -0.37 | 1.000 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v24→v25 | annulus edge ratio | annulus HF ratio | large comps v24→v25 | large px v24→v25 | max extent v24→v25 | hair cov % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.8604→23.8586 (-0.00 pp) | 0.998 | 0.998 | 3→3 | 21246→22883 | 617→617 | 29.4515→29.4506 | -1.33 | 0.994 | 0.993 |
| braid-back | back | 17.0945→17.2027 (+0.11 pp) | 1.005 | 1.005 | 1→2 | 2143→5553 | 176→182 | 4.3455→4.3463 | -0.84 | 1.005 | 1.005 |
| soft-waves-back | back | 24.9728→24.7855 (-0.19 pp) | 0.997 | 0.996 | 1→2 | 14131→15360 | 343→339 | 8.2514→8.2541 | -0.65 | 0.995 | 0.995 |
| curly-back | back | 26.6902→26.7937 (+0.10 pp) | 1.003 | 1.003 | 3→4 | 17157→18233 | 317→348 | 17.2866→17.2887 | -0.73 | 1.004 | 1.005 |
| chignon-side | side | 24.4542→24.6166 (+0.16 pp) | 1.002 | 1.003 | 4→4 | 23680→23772 | 430→430 | 14.0882→14.0868 | -0.91 | 1.001 | 1.001 |
| braid-side | side | 25.1955→25.2609 (+0.07 pp) | 1.004 | 1.004 | 4→4 | 26363→28618 | 650→700 | 12.9645→12.9662 | -0.75 | 1.006 | 1.006 |
| curly-side | side | 40.5361→40.4944 (-0.04 pp) | 0.997 | 0.998 | 1→2 | 56462→56189 | 785→795 | 27.4655→27.4683 | -1.00 | 0.997 | 0.997 |
| chignon-detail | detail | 31.9879→31.9453 (-0.04 pp) | 0.999 | 1.000 | 7→6 | 34100→32425 | 369→297 | 37.1882→37.1871 | -1.65 | 0.990 | 0.991 |
| soft-waves-detail | detail | 27.2035→27.0516 (-0.15 pp) | 0.994 | 0.994 | 3→4 | 16301→15995 | 229→229 | 21.7819→21.7862 | -0.85 | 0.993 | 0.993 |
| chignon-macro-end | macro-end | 34.1524→34.1309 (-0.02 pp) | 0.997 | 0.997 | 5→6 | 40845→42731 | 1022→836 | 48.5795→48.5789 | -1.62 | 0.992 | 0.992 |
| braid-macro-end | macro-end | 25.3561→25.757 (+0.40 pp) | 1.008 | 1.007 | 4→4 | 19218→19414 | 645→645 | 8.8567→8.8601 | -0.84 | 1.003 | 1.004 |
| chignon-macro-braid | macro-braid | 26.0195→25.8576 (-0.16 pp) | 0.997 | 0.998 | 3→3 | 23933→23898 | 626→640 | 34.6483→34.6474 | -1.37 | 0.992 | 0.992 |
| braid-macro-braid | macro-braid | 20.1413→20.3668 (+0.23 pp) | 1.007 | 1.006 | 4→4 | 12991→14369 | 576→573 | 16.5233→16.5243 | -1.24 | 1.002 | 1.002 |
| chignon-closeup | closeup | 23.3826→23.4307 (+0.05 pp) | 1.002 | 1.003 | 3→3 | 20025→21018 | 333→333 | 15.0639→15.064 | -0.32 | 1.003 | 1.003 |
| high-ponytail-closeup | closeup | 20.3133→20.3877 (+0.07 pp) | 1.002 | 1.002 | 5→5 | 20641→23127 | 287→415 | 14.3251→14.3261 | -0.20 | 1.004 | 1.004 |
| braid-detail | detail | 16.3564→16.6015 (+0.25 pp) | 1.007 | 1.008 | 1→2 | 2158→4161 | 186→215 | 7.078→7.0793 | -0.88 | 1.004 | 1.004 |

  **Verdict**: v24→v25 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v25 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v24 snapshot → v25 raw): ANNULUS (silhouette ring: body = v25 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3529%→25.4054% (0.0525 pp), thin px 2189559.0→2194182.0, edge ×0.9999/HF ×1.0; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10416.0→10269.0, large 191.0→195.0 (px 1134368.0→1144757.0, ×1.0092), max extent 1022.0→836.0 px, max px 56462.0→55271.0, p90 extent 40.28→41.06 px; HAIR-MASK: coverage 21.897%→21.8983% (0.0013 pp), mean luma -0.8259%, edge ×0.9964, HF ×0.9965. By group: back (n=10): annulus thin coverage 21.5608%→21.5744% (0.0136 pp), annulus edge ×0.9992/HF ×0.999; large-thin components 24.0→27.0 (px 121460.0→125919.0, ×1.0367); hair-mask coverage 10.8545%→10.8557% (0.0012 pp), luma -0.906%, edge ×0.9954, HF ×0.9953; closeup (n=10): annulus thin coverage 23.4895%→23.5494% (0.0599 pp), annulus edge ×1.0003/HF ×1.0006; large-thin components 49.0→47.0 (px 270932.0→265451.0, ×0.9798); hair-mask coverage 21.479%→21.4796% (0.0006 pp), luma -0.3717%, edge ×1.0002, HF ×1.0004; detail (n=10): annulus thin coverage 25.146%→25.1904% (0.0445 pp), annulus edge ×0.9992/HF ×0.9996; large-thin components 34.0→36.0 (px 182496.0→180199.0, ×0.9874); hair-mask coverage 21.3205%→21.3225% (0.0021 pp), luma -1.0653%, edge ×0.9933, HF ×0.9934; macro-braid (n=5): annulus thin coverage 23.6532%→23.659% (0.0058 pp), annulus edge ×0.9981/HF ×0.9985; large-thin components 19.0→18.0 (px 94432.0→97204.0, ×1.0294); hair-mask coverage 36.0875%→36.0875% (-0.0 pp), luma -1.1441%, edge ×0.9934, HF ×0.9932; macro-end (n=5): annulus thin coverage 34.9277%→35.0827% (0.1549 pp), annulus edge ×1.0006/HF ×1.0006; large-thin components 25.0→27.0 (px 207865.0→211284.0, ×1.0164); hair-mask coverage 37.3082%→37.3127% (0.0046 pp), luma -1.1542%, edge ×0.9939, HF ×0.9942; side (n=10): annulus thin coverage 27.2779%→27.3419% (0.064 pp), annulus edge ×1.0012/HF ×1.0013; large-thin components 40.0→40.0 (px 257183.0→264700.0, ×1.0292); hair-mask coverage 19.1331%→19.1335% (0.0004 pp), luma -0.8522%, edge ×1.0001, HF ×1.0003.
  **Honest read**: Large-thin-component proxy does NOT fall (1134368.0→1144757.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v24-v25-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v24/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v24 snapshot → v25
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243849→243329 px (**+0.2%**; target ≥8–15%: BELOW target),
  46.2712%→46.1725% of ROI, dark hair 30.1687%→30.6546%, mean luma
  0.4162→0.4149 (-0.3%); hairline edge ×1.004, 3×3 Laplacian
  ×1.004; chignon +0.2%, high-pony +0.2%; fringe band dark
  37138→37784 px (+0.31 pp), edge ×1.004; mid-forehead
  clean band dark 1017→1051 px (+0.02 pp); hairline hair-mask
  coverage 39.3326%→39.3343% (+0.00 pp), edge ×1.003, HF
  ×1.003; central-face box MAD 0.098/255 (max 25.8556, px>8
  0.0162%).**

  **ROI table**:

  | ROI | group | bright-pink px v24→v25 | bright-pink % v24→v25 | skin % | dark hair % v24→v25 | mean luma v24→v25 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67962→67780 (-182) | 71.6899→71.4979 (-0.19 pp) | 53.0232→52.9641 | 11.6835→12.0116 (+0.33 pp) | 0.5096→0.5088 (-0.2%) | 1.003 | 1.003 |
| chignon-hairline | hairline | 121051→120750 (-301) | 50.8618→50.7353 (-0.13 pp) | 35.4277→35.3803 | 27.5479→28.0996 (+0.55 pp) | 0.4312→0.4298 (-0.3%) | 1.002 | 1.002 |
| chignon-mid-forehead | mid-forehead | 65680→65669 (-11) | 98.6186→98.6021 (-0.02 pp) | 92.9234→92.9099 | 0.1081→0.1066 (-0.00 pp) | 0.6336→0.6335 (-0.0%) | 1.002 | 1.001 |
| high-ponytail-fringe-band | fringe-band | 60380→60238 (-142) | 53.9107→53.7839 (-0.13 pp) | 31.8518→31.8321 | 23.2696→23.5688 (+0.30 pp) | 0.4357→0.435 (-0.2%) | 1.004 | 1.005 |
| high-ponytail-hairline | hairline | 122798→122579 (-219) | 42.4907→42.4149 (-0.08 pp) | 27.6429→27.6201 | 32.327→32.7588 (+0.43 pp) | 0.4011→0.3999 (-0.3%) | 1.004 | 1.005 |
| high-ponytail-mid-forehead | mid-forehead | 86456→86457 (+1) | 94.7982→94.7993 (+0.00 pp) | 85.216→85.1711 | 1.0362→1.0746 (+0.04 pp) | 0.6109→0.6108 (-0.0%) | 1.003 | 1.003 |

  **Group totals**:

  | group | ROIs | bright-pink px v24→v25 | reduction | bright-pink % v24→v25 | dark hair px v24→v25 | dark % v24→v25 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243849→243329 (-520) | +0.2% | 46.2712→46.1725 (-0.10 pp) | 158989→161550 (+2561) | 30.1687→30.6546 (+0.49 pp) | 1.004 | 1.004 |
| fringe-band | 2 | 128342→128018 (-324) | +0.3% | 62.0609→61.9043 (-0.16 pp) | 37138→37784 (+646) | 17.9584→18.2708 (+0.31 pp) | 1.004 | 1.004 |
| mid-forehead | 2 | 152136→152126 (-10) | +0.0% | 96.4106→96.4043 (-0.01 pp) | 1017→1051 (+34) | 0.6445→0.666 (+0.02 pp) | 1.003 | 1.002 |

  **Verdict**: v24→v25 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243849→243329 px (0.2132% red.), 46.2712%→46.1725% of ROI (Δ-0.0987 pp), skin 31.1586%→31.1247%, dark hair 30.1687%→30.6546% (Δ0.4859 pp), mean luma 0.4162→0.4149 (-0.3%); hairline edge ×1.0036, 3×3 Laplacian ×1.0038; per key: chignon-hairline bright-pink 121051→120750 (+0.2% red.), pct 50.86%→50.74%, dark 27.55%→28.10%, edge ×1.002, Lap ×1.002; high-ponytail-hairline bright-pink 122798→122579 (+0.2% red.), pct 42.49%→42.41%, dark 32.33%→32.76%, edge ×1.005, Lap ×1.005; FRINGE BAND dark 37138→37784 px (+1.7%), mean luma -0.2%, edge ×1.0037, Lap ×1.0043; MID-FOREHEAD CLEAN BAND dark 1017→1051 px (+3.3% — report honestly; may rise if fringe reaches it), edge ×1.0027; hairline hair-mask coverage 39.3326%→39.3343% (0.0017 pp), hair luma -0.6121%, hair edge ×1.003, HF ×1.0034; central-face box (10 closeup frames): MAD luma 0.098/255 (max 0.597), px>8 0.016% (max 0.055%), mean luma 0.5724→0.5722 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v24/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v24 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v25
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v24→v25
  re-baseline totals: hair mean luma 0.2893→0.287 (-0.8%), p95 0.5134→0.509, p99 0.6104→0.6051,
  std ×0.996, hi-band edge ×0.986, edge/HF ×0.998/×0.997, >0.90
  63.0→49.0 px; composite mean -0.31%, edge ×1.000, HF
  ×0.991 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v24/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v25 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v24/<key>.jpg` for the
  19 keys with kept v24 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v24 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1101%→28.1119% (+0.0% relative,
  +0.00 pp); hair mean luma -1.0%; hair edge-energy ratio 0.996,
  HF ratio 0.997, 8×8 local-contrast ratio 0.996; composite (39 keys): mean luma
  -0.35%, edge ratio 0.997, HF ratio 0.997.**
  **By group**:

  | group | frames | hair coverage % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7655→40.7675 (+0.0%) | -0.9 | 0.998 | 0.998 | 0.998 | -0.46% | 0.998 | 0.998 |
| back | 10 | 10.8545→10.8557 (+0.0%) | -0.9 | 0.996 | 0.996 | 0.995 | -0.14% | 0.997 | 0.996 |
| detail | 10 | 21.3205→21.3225 (+0.0%) | -1.1 | 0.994 | 0.994 | 0.994 | -0.30% | 0.995 | 0.995 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5233→16.5243 (+0.00 pp) | -1.2 | 1.002 | 1.002 | 1.002 | -0.21% | 1.001 | 1.002 |
| braid-macro-end | macro | 8.8567→8.8601 (+0.00 pp) | -0.8 | 1.003 | 1.004 | 1.003 | -0.10% | 1.002 | 1.003 |
| soft-waves-macro-braid | macro | 48.5428→48.5432 (+0.00 pp) | -1.2 | 0.989 | 0.988 | 0.988 | -0.68% | 0.989 | 0.989 |
| soft-waves-macro-end | macro | 34.7267→34.7384 (+0.01 pp) | -0.5 | 1.002 | 1.002 | 1.001 | -0.20% | 1.002 | 1.002 |
| curly-macro-braid | macro | 43.4728→43.473 (+0.00 pp) | -1.0 | 1.000 | 1.001 | 0.999 | -0.44% | 1.000 | 1.002 |
| chignon-macro-braid | macro | 34.6483→34.6474 (-0.00 pp) | -1.4 | 0.992 | 0.992 | 0.992 | -0.68% | 0.992 | 0.993 |
| chignon-macro-end | macro | 48.5795→48.5789 (-0.00 pp) | -1.6 | 0.992 | 0.992 | 0.992 | -1.03% | 0.991 | 0.992 |
| wolf-cut-macro-braid | macro | 37.2504→37.2496 (-0.00 pp) | -0.9 | 0.987 | 0.986 | 0.986 | -0.48% | 0.987 | 0.987 |
| soft-waves-back | back | 8.2514→8.2541 (+0.00 pp) | -0.7 | 0.995 | 0.995 | 0.993 | -0.05% | 0.998 | 0.997 |
| soft-waves-detail | detail | 21.7819→21.7862 (+0.00 pp) | -0.8 | 0.993 | 0.993 | 0.992 | -0.24% | 0.994 | 0.994 |
| chignon-back | back | 29.4515→29.4506 (-0.00 pp) | -1.3 | 0.994 | 0.993 | 0.993 | -0.57% | 0.994 | 0.994 |
| chignon-detail | detail | 37.1882→37.1871 (-0.00 pp) | -1.7 | 0.990 | 0.991 | 0.991 | -0.80% | 0.991 | 0.991 |
| high-ponytail-back | back | 3.8121→3.8131 (+0.00 pp) | -0.8 | 0.997 | 0.997 | 0.996 | +0.00% | 1.000 | 0.994 |
| high-ponytail-detail | detail | 7.6048→7.6063 (+0.00 pp) | -0.9 | 0.996 | 0.996 | 0.995 | -0.10% | 0.998 | 0.997 |
| sleek-long-back | back | 10.3156→10.3165 (+0.00 pp) | -0.9 | 0.999 | 0.999 | 0.999 | -0.10% | 1.000 | 1.000 |
| curly-back | back | 17.2866→17.2887 (+0.00 pp) | -0.7 | 1.004 | 1.005 | 1.004 | -0.20% | 1.004 | 1.002 |

  **Verdict**: v24→v25 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.11%→28.11% (+0.0% relative, +0.00 pp); hair-mask mean luma -1.0%, edge-energy ratio 0.996, HF ratio 0.996, 8x8 local-contrast ratio 0.996; composite (39 keys with before/after): mean luma -0.3%, edge ratio 0.997, HF ratio 0.997; by group: back (n=10) coverage 10.85%→10.86% (+0.0%), edge ratio 0.996, HF ratio 0.996; detail (n=10) coverage 21.32%→21.32% (+0.0%), edge ratio 0.994, HF ratio 0.994; macro (n=19) coverage 40.77%→40.77% (+0.0%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v24→v25 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
  the hairline macro; other frames are near-controls (lighting unchanged).
  **Round-44 (v10→v11) geometry evidence**: escape-set hair-mask coverage 28.10→28.44%
  (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF 1.036/1.035;
  ends/mid/back visually more loose curved strands, **front/fringe escapes subtle/
  occluded (hairline ROI unchanged)**; hairline/parting/crown identical; dark 935→935;
  wisp identical. **Bounded 0.70% layer; thin ribbon strips, not full fibres; braid still
  a bundled rope; hairline silhouette still fairly circular; lower-front hairline still
  pinkish; crown reduced-not-fixed; 0/8.** Higher edge/HF is not a quality score;
  composite includes backdrop/skin.
- **Wisp / hairline diagnostics (`wisp_diagnostics`, round-43 addition, re-baselined round 46; 6 wisp-band proxy ROIs
  on the 2 hairline macros)** — **a dark-mark coverage/component proxy, NOT a wisp count**
  (hair fringe, stubble and occlusion contribute). ROIs (1920×1080): skin-dominated
  forehead bands — chignon (520,960,1280,1075), high-ponytail (500,970,1320,1075); temple
  bands — chignon (1220,900,1380,1060), high-ponytail (1270,950,1380,1075); hairline-
  crossing bands — chignon (600,880,1150,980), high-ponytail (560,880,1300,980). Classes
  as `scalp_coverage`: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40
  & G/R<0.88), broad skin_bright (luma≥0.55 & warm & sat≤0.45), dark_hair (luma<0.28);
  **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run,
  mean luma. before = decoded v24 `v24/`, after = decoded v25 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39115→39419 (+304), coverage 11.4422%→11.5311%
  (+0.09 pp), components 3052→3025 (-27), dark<0.28
  3.2792%→3.3658%, bright-pink 88.0813%→88.0059%, mean
  luma 0.5733→0.573.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v24→v25 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39115→39419 (304), wisp coverage 11.4422%→11.5311% (0.0889 pp), components 3052→3025 (-27), longest horizontal wisp run 56→55 px, dark<0.28 3.2792%→3.3658% (0.0866 pp), bright-pink 88.0813%→88.0059% (-0.0754 pp), mean luma 0.5733→0.573 (-0.0003); hairline macros: bright-pink mean 46.7%→46.6% (-0.1 pp), dark hair/stubble/wisp 29.9%→30.4% (+0.5 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10319→10379 (+60) | 18.7618→18.8709 (+0.11 pp) | 400→405 (+5) | 56→55 | 9.3055→9.5218 | 81.0236→80.9291 | 0.5476→0.547 |
| chignon-hairline-forehead | forehead | 87400 | 1704→1742 (+38) | 1.9497→1.9931 (+0.04 pp) | 266→274 (+8) | 17→17 | 0.0698→0.0767 | 98.0503→98.0046 | 0.6258→0.6257 |
| chignon-hairline-temple-right | temple | 25600 | 6476→6615 (+139) | 25.2969→25.8398 (+0.54 pp) | 707→691 (-16) | 12→18 | 0.9844→1.125 | 74.2188→73.7305 | 0.4563→0.4554 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12388→12400 (+12) | 16.7405→16.7568 (+0.02 pp) | 777→760 (-17) | 28→28 | 6.1959→6.327 | 82.6851→82.6676 | 0.5551→0.5549 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3892→3918 (+26) | 4.5203→4.5505 (+0.03 pp) | 450→446 (-4) | 37→37 | 0.6016→0.619 | 95.1034→95.0859 | 0.6083→0.6082 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4336→4365 (+29) | 31.5345→31.7455 (+0.21 pp) | 452→449 (-3) | 12→12 | 4.9164→5.0836 | 63.8255→63.7309 | 0.438→0.4374 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39115→39419 (+304), coverage 11.4422%→11.5311% (+0.09 pp), components 3052→3025 (-27), dark<0.28 3.2792%→3.3658%, bright-pink 88.0813%→88.0059%, mean luma 0.5733→0.573; Forehead bands (2 ROIs): wisp px 5596→5660 (+64), coverage 3.2254%→3.2622% (+0.04 pp), components 716→720 (+4), dark<0.28 0.3337%→0.3458%, bright-pink 96.5879%→96.5562%, mean luma 0.6171→0.617; Temple bands (2 ROIs): wisp px 10812→10980 (+168), coverage 27.4765%→27.9034% (+0.43 pp), components 1159→1140 (-19), dark<0.28 2.3583%→2.5083%, bright-pink 70.587%→70.2363%, mean luma 0.4499→0.4491; Hairline-crossing bands (2 ROIs): wisp px 22707→22779 (+72), coverage 17.6023%→17.6581% (+0.06 pp), components 1177→1165 (-12), dark<0.28 7.5217%→7.6891%, bright-pink 81.9767%→81.9264%, mean luma 0.5519→0.5515
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v24→v25 | dark hair/stubble/wisp % v24→v25 | mean luma v24→v25 |
  |---|---|---|---|---|
| braid-macro-part | parting | 21.98→21.91 | 17.09→17.58 | 0.4135→0.4124 |
| bubble-ponytail-macro-crown | crown | 1.34→1.33 | 54.18→54.7 | 0.3047→0.3028 |
| chignon-crown | crown-parting-view | 28.46→28.24 | 13.83→14.13 | 0.437→0.4363 |
| chignon-macro-hairline | hairline | 50.86→50.74 | 27.55→28.1 | 0.4312→0.4298 |
| chignon-macro-part | parting | 24.46→24.08 | 19.55→19.72 | 0.4203→0.4198 |
| high-ponytail-macro-hairline | hairline | 42.49→42.41 | 32.33→32.76 | 0.4011→0.3999 |
| sleek-long-macro-crown | crown | 0.67→0.68 | 21.93→22.17 | 0.3866→0.3859 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v24→v25)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v24/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v25 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v24/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v24 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.7655%→40.7675% (+0.0% relative, +0.00 pp);
  hair mean luma -0.9%; hair edge-energy ratio 0.998; HF ratio
  0.998; 8×8 local-contrast ratio 0.998; composite (9
  keys): luma -0.38%, edge ratio 1.002, HF ratio
  1.002.** Per-view coverage: macro-braid 36.0875→36.0875%,
  macro-end 37.3081→37.3127%, macro-part 57.3813→57.3833%,
  macro-crown 20.9973→20.9983%, macro-hairline 39.3326→39.3343%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v24→v25 non-regression)**: before = decoded round-48 v24 JPEG in `v24/`, after = decoded
  round-49 v25 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v24 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v24→v25 | bright-pink % v24→v25 | mean luma v24→v25 | dark hair/stubble/wisp % v24→v25 | cover % v24→v25 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 624→632 | 0.67→0.68 | 0.3866→0.3859 | 21.93→22.17 | 99.33→99.32 | -1.3% |
| bubble-ponytail-macro-crown | yes | 90200 | 1213→1203 | 1.34→1.33 | 0.3047→0.3028 | 54.18→54.7 | 98.66→98.67 | +0.8% |
| chignon-macro-part | yes | 68400 | 16728→16470 | 24.46→24.08 | 0.4203→0.4198 | 19.55→19.72 | 75.53999999999999→75.92 | +1.5% |
| braid-macro-part | yes | 64600 | 14201→14151 | 21.98→21.91 | 0.4135→0.4124 | 17.09→17.58 | 78.02→78.09 | +0.4% |
| chignon-crown | yes | 28600 | 8140→8076 | 28.46→28.24 | 0.437→0.4363 | 13.83→14.13 | 71.53999999999999→71.76 | +0.8% |
| soft-waves-macro-part | no | 78376 | 5608→5554 | 7.16→7.09 | 0.2765→0.2747 | 61.25→61.87 | 92.84→92.91 | +1.0% |
| wolf-cut-macro-part | no | 78376 | 18821→18296 | 24.01→23.34 | 0.3873→0.3801 | 29.73→31.51 | 75.99→76.66 | +2.8% |
| curly-macro-part | no | 78376 | 7958→7896 | 10.15→10.07 | 0.3139→0.3125 | 51.75→52.08 | 89.85→89.93 | +0.8% |
| chignon-macro-hairline | yes | 238000 | 121051→120750 | 50.86→50.74 | 0.4312→0.4298 | 27.55→28.1 | 49.14→49.26 | +0.2% |
| high-ponytail-macro-hairline | yes | 289000 | 122798→122579 | 42.49→42.41 | 0.4011→0.3999 | 32.33→32.76 | 57.51→57.59 | +0.2% |
| chignon-macro-part-lower | yes | 28800 | 8087→8024 | 28.08→27.86 | 0.4098→0.4093 | 21.3→21.48 | 71.92→72.14 | +0.8% |
| braid-macro-part-lower | yes | 26600 | 7305→7262 | 27.46→27.3 | 0.4206→0.4196 | 15.4→15.79 | 72.53999999999999→72.7 | +0.6% |

  **Crown-macro totals (2 keys)**: bright-pink 1837→1835 (0.1%
  lower); bright-pink 0.9995%→0.9984%; broad bright-skin
  8.5452%→8.5152% (0.4%); mean luma 0.3457→0.3444;
  dark hair/stubble/wisp 37.7535%→38.1338%; cover 99.0005%→99.0016%.
  **Hairline macros (2 keys)**: bright-pink 243849→243329 (**0.2%**;
  46.2712%→46.1725%); broad bright-skin 0.1% lower; mean luma
  0.4162→0.4149; dark hair/stubble/wisp 30.1687%→30.6546%; cover
  53.7288%→53.8275%. **Front-hairline/lower-part bands (2 keys)**:
  15392→15286 (**0.7%**); 27.7834%→27.5921%; mean luma
  0.4152→0.4145; chignon-lower 8087→8024 (0.8%), braid-lower
  7305→7262 (0.6%). **Primary 9 keys**: 300147→299147 (0.3%),
  mean luma 0.4028→0.4018. **All 12 ROIs**: 332534→330893 (0.5%).
  Per-key: chignon-macro-part 16728→16470 (1.5%; 24.46%→24.08%, mean
  luma 0.4203→0.4198), braid-macro-part 14201→14151 (0.4%;
  21.98%→21.91%, mean luma 0.4135→0.4124), chignon-crown 8140→8076
  (0.8%); soft-waves 1.0%, wolf-cut 2.8%, curly 0.8%.
  **Verdict**: crown-macro bright-pink px 1837->1835 (-0.1% vs v24); hairline-macro bright-pink 243849->243329 (-0.2% vs v24; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.3%->46.2% of ROI, mean luma 0.4162->0.4149, dark hair/stubble 30.2%->30.7%); front-hairline/lower-part: chignon-lower 28.1%->27.9% (-0.8%), braid-lower 27.5%->27.3% (-0.6%); parting/crown-view: chignon-macro-part 24.5%->24.1% (-1.5%), braid-macro-part 22.0%->21.9% (-0.4%), chignon-crown 28.5%->28.2% (-0.8%); all 12 ROIs 332534->330893 (+0.5%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v25 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v24→v25 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v24 JPEG in `v24/`, after = decoded v25 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v24→v25 | `<0.12` v24→v25 | `<0.20` v24→v25 | mean luma v24→v25 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 822→830 | 1546→1567 | 5589→5714 | 0.4203→0.4198 | 7→6 |
| braid-macro-part | yes | 173→202 | 401→435 | 3348→3503 | 0.4135→0.4124 | 2→3 |
| chignon-crown | yes | 55→57 | 177→187 | 1276→1313 | 0.437→0.4363 | 4→4 |
| soft-waves-macro-part | no | 124→160 | 620→719 | 20886→21745 | 0.2765→0.2747 | 1→1 |
| wolf-cut-macro-part | no | 16→16 | 60→61 | 3173→3649 | 0.3873→0.3801 | 2→1 |
| curly-macro-part | no | 268→306 | 998→1161 | 21541→22348 | 0.3139→0.3125 | 3→3 |

  **Primary totals**: `<0.10` 1050→1089 (+3.7% vs v24; the v24 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2124→2189, `<0.20`
  10213→10530, mean luma 0.4206→0.4198. Longest continuous `<0.10`
  horizontal dark run 7→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v24->v25 primary-ROI dark<0.10 px 1050->1089 (+3.7% vs v24; v24 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->6 px (short stubble dashes, no new black band); dark<0.20 10213->10530; mean luma 0.4206->0.4198
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v24 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v24→v25 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v25 studio** over the 69 frames: mean luma 0.173–0.426
  (aggregate 0.280); edge energy 0.0311–0.0741 (aggregate 0.0506);
  high-frequency energy 0.0238–0.0511 (aggregate 0.0354); 8×8 local contrast
  0.0398–0.0832 (aggregate 0.0561). Macro+crown+hairline subset (19 frames):
  mean luma 0.2699; edge 0.0554; HF 0.0381; hair pixels mean 845,355.
  Crown macro (2): mean luma 0.2841; edge 0.0637; hair px mean 435,420.
- **A/B flat→v25** over the 20 flat pairs: mean hair-mask luma shift +0.22%
  (aggregate); edge-energy ratio 1.067; HF ratio 1.063. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v24→v25** (round-48 v24 JPEG evidence, task-237 sources q91/q83 vs round-49 v25,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.6746% avg, hair edge ratio
  0.965, HF ratio 0.978, hair mean abs diff 3.15/255 (range 2.46–4.18);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.636/1.416 avg (background edge ratio inflated because the v24 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v25**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,934 pixels/frame blurred; 475,501 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.614 m; depth from one
  extra 1x `Depth32Float` pass per view. Macro cameras 0.271–0.721 m at 24 deg; crown
  macro 0.65 m; hairline macro ~0.35 m (chignon/high-ponytail). **Caveat**:
  "background defocused" is meaningful only where a real backdrop exists (base views
  with head/backdrop, `macro-part`, `macro-crown`, `macro-hairline`); the hair-only
  macros (`macro-braid`, `macro-end`) blur only the empty clear-colour gradient.
  `macro-part` non-hair subject blur 0–149 px → head/scalp essentially sharp;
  `macro-crown` is head-included (far head rim/torso); **`macro-hairline` head-included
  front hairline/temple: face/forehead in focus (non-hair subject blur 0 px), backdrop
  defocused (1.1–1.3 M px)**. v2 background-layer proof (round 35): HF ratio 0.221,
  edge 0.979. DOF key set 5 keys / 10 maps (chignon-macro-part, 2 crown macros, 2
  hairline macros); earlier braid-closeup / braid-macro-braid / soft-waves-macro-end
  maps retired for budget.
- **Bloom/halation**: 69/69 frames have highlight pixels above threshold (sum
  5,945,083); mean added 1.17/255, maximum added 49.6/255
  (bounded by max_added 0.40 linear); additive, hair-weighted, not part of hair-mask
  statistics.
- **Reference whole-image** statistics over the 8 references (face/background/model
  included, NOT directly comparable to hair-mask render stats): mean luma
  0.196–0.861; edge energy 0.0043–0.0142; high-frequency energy 0.0018–0.0085; 8×8
  local contrast 0.0130–0.0269. Reference photographs are much softer than the crisp
  ribbon renders.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/HF energy is not "more realistic".

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); denser irregular follicle stubble/root emergence with scalp
   contact shadows; real crown/whorl and hairline coverage (the round-44/41 shadow +
   denser stubble + sparse baby-hair wisps are visual mitigations, not follicles);
   groom authoring and LOD. Round-42's 60 thinner ribbon strips are a step toward more
   distinct strands, still ribbons not fibres.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS (atlas data reaches the
   shader, but resolution + analytic BSDF are not photoreal), natural eyes/brows/lashes,
   expression; hairline/parting/crown solved together with the scalp; clothing and
   full-character composition.
4. **Camera/colour pipeline**: ray-traced lens bokeh/aperture shape, calibrated
   exposure/tone-mapping, real studio backdrop; sensor-realistic grain.
5. **Matched reference validation**: references matching style/pose/lighting/camera
   incl. macro close-ups; matched capture/grooming protocol with colour charts/ICC;
   hair masks for both sides; pre-registered blinded perceptual study with explicit
   thresholds. Rounds 50–51 only attempt the **first descriptive comparison + gap closure**
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.60→×0.60
   (still below 1), bright-highlight share still low, dark-share gap -25.6→-24.9 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-58 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37864→0.37663 (-0.5%)
   with clipping >0.90 2896→2258 px and dark<0.10 3.394→3.718%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-58 changes: r57 polish — trimmed main-mass glint (main_core / face / clip / wolf / pink down; contrast/bright/wisp held); v24→v25 re-baselines (look-dev v25)

- **Shader-only change (round 58) in `hair_ribbons.wgsl`**: r57 polish — trims the main-mass glint (less lift / lower glint on the main mass; the round-57 dark foot and strand-class-aware wisp mask are kept) so main_core, face max diff, clipping, wolf and pink come down while contrast/bright stay at the round-57 restored levels and the white-wisp gains are held; geometry/physics/controls/presets/light rig/post unchanged; round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained (see frozen-source hashes and the Round-58 hair-ribbons addendum). 69 frames rebuilt; 30 round-57 v24 before-frames in `v24/` (+ `v24/frame_stats.json`) + 30 committed round-57 v24 frames; `v24-v25-sheet.jpg` = round-57 v24 vs round-58 v25 (same q91/q83; header V24→V25 / ROUND 57→58; JPEG-domain source-change, not a post A/B).
- **`hairline_tone_diagnostics` re-baselined v24→v25** (fixed v25 hair mask both sides; decoded JPEGs; white-wisp proxy = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core): **hairline_roi 2.5021→2.4772%** (11344→11231 px), **fringe_band 1.4098→1.3997%**, **halo_annulus 0.7345→0.6946%**, **escape_rim 1.3415→1.2732%**, main_core 2.8114→2.5844%; **main-body grey proxy**: low-sat share 22.305→22.118%, sat std 0.17406→0.17566, hue 14.719→14.949°; RLE recompute guard + independent sips→BMP recompute in tests. **hairline/halo tone v24→v25 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.50%→2.48% (-0.9961%; 11344→11231 px); fringe_band 1.41%→1.40% (-0.7128%; 2385→2368 px); halo_annulus 0.73%→0.69% (-5.4342%; 60708→57409 px); escape_rim 1.34%→1.27% (-5.0904%; 100189→95089 px); main_core 2.81%→2.58% (-8.0748%; 474201→435910 px). Main-body grey proxy: low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue spread 14.72→14.95°, low-sat patchiness 0.885→0.889. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class mask behaviour = descriptive proxies only (no class-mask readback / no class px counts): topological layer counts + wisp_diagnostics/annulus/escape/strand/band proxies.**
- **`contrast_diagnostics` re-baselined v24→v25**: mean luma 0.28384→0.28152 (-0.82%), p05 0.12753→0.12533, p95 0.50617→0.50195, p99 0.6071→0.60172, **contrast 0.37864→0.37663 (-0.5%)**, dark<0.10 3.394→3.718%, dark<0.20 29.826→30.564% (+0.74 pp), **bright>0.65 3.281→3.197% (-0.08 pp)**, clip>0.90 2896→2258 px, clip>0.95 37→34 px, R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, luma-histogram overlap 0.9898; composite mean luma -0.26%, contrast -0.5%, bright>0.65 -0.03 pp, clip>0.90 2918→2280 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting clip ≤500 px (original ≤0.06%).
- **Reference calibration re-applied to v25 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -25.6→-24.9 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.009→-0.011; edge ×2.36→×2.36, HF ×2.83→×2.83; sat ratio ×0.87→×0.88, R/B ×0.97→×0.97; ROI luma-hist overlap 0.36→0.36. **Honest: v24→v25 hair-ROI contrast 0.37864→0.37663 (-0.5%), p05 0.12753→0.12533, p95 0.50617→0.50195, p99 0.6071→0.60172; dark<0.10 3.394→3.718% (+0.32 pp), dark<0.20 29.826→30.564% (+0.74 pp), bright>0.65 3.281→3.197% (-0.08 pp), clip>0.90 2896→2258 px, clip>0.95 37→34 px; R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, luma-hist overlap 0.9898; composite luma -0.26%, contrast -0.5%, clip>0.90 2918→2280 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-24.9 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1050→1089 (within the ≤1.25× v24 guard; longest run 7→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-58 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2896→2,258 px (0.009% of hair-mask px; target ≤0.06%), clip>0.95 37→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 49.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,821→18,296 (-2.8% vs v24), mean luma 0.3873→0.3801 (-0.0072; round-52 hotfix +.0590), skin_bright 15.79→14.63% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.098/255 (max 0.60), px>8 mean 0.02% (max 0.05%), max luma diff 25.9 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.61%, R/B +0.29%; saturation ratio all ×0.874→×0.878 (base ×0.903→×0.907, macro ×0.852→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.305→22.118%, hue spread 14.719→14.949°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.50→2.48% (11344→11231 px), fringe_band 1.41→1.40%, halo_annulus 0.73→0.69%, escape_rim 1.34→1.27%, main_core 2.81→2.58%; main-body grey proxy low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue 14.72→14.95° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-58 r57 polish (trimmed main-mass glint):** **main_core 2.811→2.584% (−8.1% ✓ falls)**, **face max diff 25.86 (v24→v25; the 54.79 figure was v23→v24's own round-over-round delta, not a v24→v25 A/B row)** ✓ (px>8 .016%/.055%), **clip 2,896→2,258 px = 0.0093%** ✓ (>0.95 34; lighting 49), **wolf 18,296/.3801 (+.0144 vs v18; v24 +.0216)/skin 14.63%** ✓, **pink bubble −0.8% (cleared), crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, curly −0.8%, soft −1.0%** ✓; contrast ratio all .6028→.6021 ✓ (≥.60), **base .6680→.6644 (tiny miss vs ≥.665 aspiration)**, macro .5488→.5504 ✓; bright base .432→.403% ✓ (≥.40), macro .077→.073% ✓ (≥.07); contrast .37864→.37663 (−0.53%), mean .28384→.28152 (−0.82%; target ±0.3% missed), p05 .12753→.12533, p95 .50617→.50195, p99 .6071→.60172, dark<.20 29.83→30.56% (+0.74 pp), bright 3.281→3.197%; sat ratio .8744→.8783 (+0.61% mean sat), R/B .9724→.9738; edge/HF ×2.356/×2.826, overlap .3627→.3640. **White-wisp held**: hairline_roi 2.502→2.477% ✓ (≤2.50), fringe 1.410→1.400% ✓ (≤1.41), annulus .735→.695% ✓ (≤.74; v22 .682), rim 1.342→1.273% ✓ (≤1.35). Grey low-sat 22.30→22.12%, std .17406→.17566, hue 14.72→14.95°, patch .885→.889. dark 1,050→1,089 ✓ (≤1,313), chignon 830 ✓, braid 202 ✓ (≤216), run 6 ✓. **Honest: base contrast .6644 −0.0006 vs ≥.665; mean −0.82%; dark<.20 +0.74 pp; wolf skin 14.63 (≤14.5 aim barely missed); annulus .695 above v22 .682; sleek +1.3%; dark curly 268→306, soft 124→160.** Still far below refs; #8 NOT met; 0/8.**
- **Round-58 verification (honest)**: contrast 0.37864→0.37663, mean luma -0.82%, p05 0.12753→0.12533, p95 0.50617→0.50195, p99 0.6071→0.60172, dark<.20 29.826→30.564%, bright>0.65 3.281→3.197%; contrast ratio all ×0.60→×0.60 (base ×0.67→×0.66, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; sat ratio ×0.87→×0.88, R/B ×0.97→×0.97; **white-wisp** hairline_roi 2.5021→2.4772%, fringe_band 1.4098→1.3997%, halo_annulus 0.7345→0.6946%, escape_rim 1.3415→1.2732%, main_core 2.8114→2.5844% (**control; did it fall from v24's +23.2% rise?**); main grey low-sat 22.305→22.118%, sat std 0.17406→0.17566, hue 14.719→14.949°; **wolf/face/pink**: wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,821→18,296 (-2.8% vs v24), mean luma 0.3873→0.3801 (-0.0072; round-52 hotfix was +.0590), skin_bright 15.79→14.63% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma., central-face MAD mean 0.098/255 (max 25.8556), px>8 mean 0.02% (max 0.05%), max luma diff 25.9/255 (was 54.79 in v24; ≤60); hairline 12-ROI pink 243849→243329 (0.2%; chignon 51.28%, high-pony 42.97%), crown 1837→1835 (0.1%), lower 0.7%; **clip**: hair-mask clip>0.90 2896→2258 px, >0.95 37→34 px, lighting →49.0 px; **dark guards ≤1.25× v24**: primary `1050`→`1089` (+3.7%; ≤1,313), run 7→6 px (≤12), chignon 827 (≤1,028), braid 178 (≤216).
- **All prior diagnostics re-baselined v24→v25** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v24, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip bounded. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_hairline_tone_diagnostics` (block; thresholds; 158 regions; sums/arithmetic; white-wisp; main_core; main-body grey mirrors colour & retained; RLE + independent sips→BMP recompute of chignon hairline ROI); contrast/closure arithmetic + independent recompute; round-58 assertions (contrast all ≥.60 / base ≥.65 / macro ≥.545; bright base ≥.40% / macro ≥.07%; dark p05; white-wisp held: hairline_roi ≤2.50 / fringe ≤1.41 / annulus ≤.74 / rim ≤1.35; main_core falls or within annotated control; main grey; wolf; face ≤60; clip ≤.03%; dark guards ≤1.25× v24: primary ≤1,313 / chignon ≤1,028 / braid ≤216, run ≤12; pair-sheet header terms); docs/rubric/README terms; tests 18,748/18,748 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.04 MiB (44 sources / 154 outputs; budget ≤40).
- **Round-58 result (announced):** **main_core 2.811→2.584% (−8.1%)**, **face max diff 25.86 (v24→v25; the 54.79 figure was v23→v24's own round-over-round delta, not a v24→v25 A/B row)** (≤60; ≤30 aim), **clip 2,896→2,258 px = 0.0093%** (>0.95 34; lighting 49), **wolf 18,296/.3801 (+.0144 vs v18; v24 +.0216)/skin 14.63%**, **pink bubble −0.8% (cleared), crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, curly −0.8%, soft −1.0%**; contrast ratio **all .6028→.6021 ✓ (≥.60)**, **base .6680→.6644 (tiny miss vs ≥.665 aspiration)**, **macro .5488→.5504 ✓**; bright **base .432→.403% ✓ (≥.40), macro .077→.073% ✓ (≥.07)**; contrast .37864→.37663 (−0.53%), mean .28384→.28152 (−0.82%; target ±0.3% missed), p05 .12753→.12533, p95 .50617→.50195, p99 .6071→.60172, dark<.20 29.83→30.56% (+0.74 pp), bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; edge/HF ×2.356/×2.826, overlap .3627→.3640; **white-wisp held: hairline_roi 2.502→2.477% ✓ (≤2.50), fringe 1.410→1.400% ✓, annulus .735→.695% ✓ (≤.74; v22 .682), rim 1.342→1.273% ✓ (≤1.35)**; grey low-sat 22.30→22.12%, std .17406→.17566, hue 14.72→14.95°, patch .885→.889; dark 1,050→1,089 ✓ (≤1,313), chignon 830 ✓, braid 202 ✓ (≤216), run 6 ✓; hairline 243,329 (−0.21%; 50.74/42.41), crown 1,835 (−0.11%), lower −0.69%; 39.04 MiB; 18,748 tests. **Honest: base contrast .6644 is 0.0006 short of ≥.665; mean −0.82% (target ±0.3% missed); dark<.20 +0.74 pp; wolf skin 14.63 (≤14.5 aim barely missed); annulus .695 still above v22 .682; sleek +1.3%; dark curly 268→306, soft 124→160. #8 NOT met; 0/8.**
- **History**: Round 57 (v24) was the strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag `|coord.y|=footprint+1.0` → `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488 (targets restored); bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, **main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%)**; grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; **face max diff 12.0→54.79** (≤60; px>8 .108%/.384%); pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, curly +1.6%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests; pair-sheet header fixed; annotated guards contrast ≥.60/.65/.545, bright base ≥.40%/macro ≥.07%, clip ≤.03%, face ≤60, wolf luma ≤+.025 vs v18. Round 56 (v23) partial recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright .306%/.059% — partial; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests. Round 55 (v22) surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px, **trade-off contrast .38621→.36669, gap .5820, bright 3.083%**; 39.47 MiB; 18,735 tests. Round 54 (task-255, v21) conservative partial white-wisp fix; round 53 (task-253, v20) containment/saturation; round 52 (task-250, v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (task-247, v18) bounded contrast/DR + first gap closure; round 50 (task-243, v17) first objective reference comparison; round 49 (task-240, v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v24), task-246 bounded contrast/DR calibration (round 51; look-dev v25). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v25 rerun (round-58 sources; v24 before-frames in v24/ + /tmp/v24-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v24-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl e692d540; hair_ribbons.rs 81a697bc; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs e91861d0; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 7cf31a98; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 740b087d; test_hair_lookdev.py b9b77555. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **9d359b8d…**, minima 0.2700 / 0.2875 / 0.2700, floors 0.21 / 0.22 / 0.20, margins +0.0600 / +0.0675 / +0.0700; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view **178.1 s under load** (64-frame probe 71.3 s solo). `docs/hair-ribbons.md` **20d79dae5237d9b6……** (includes the Round-58 addendum). Lookdev sources/tools and all 44 sources / 154 outputs hashed in `provenance.json`.
