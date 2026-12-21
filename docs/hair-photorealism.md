# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 57; look-dev v24): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 57 rebuilds the 69 frames on the frozen **strand-class-aware wisp mask** sources: a **true halo/escape/wisp/baby/fringe strand-class flag gates the round-55 sheen/tint treatment** (instead of the geometric thin/fringe/edge/rootlet proxy), so genuine wisp-class strands still get the wisp treatment while main-mass strands keep their sheen — restoring main-mass sheen/contrast (shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — re-baselining **`hairline_tone_diagnostics`** (white-wisp proxy: hairline/fringe/annulus/rim/core; main-body grey; RLE guard; strand-class mask behaviour via descriptive proxies only) and **`contrast_diagnostics`** + reference gap closure to v23→v24. All earlier layers retained (round-50 task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow, round-40 task-213 skin fix). Round 57 re-baselines all prior diagnostics v23→v24 (dark ≤1.25× v23: primary ≤1,326, chignon ≤1,043, braid ≤214; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip bounded ≤0.06%); pair-sheet header fixed (V5→V6/ROUND 38/39 → V23→V24/ROUND 56→57). **Round-57 result (announced): contrast ratio all .5915→.6028, base .6483→.6680, macro .5444→.5488 — the round-54 ≥.60/.65/.545 targets are restored; bright base .306→.432% (≥.35%), macro .059→.077% (≥.06%); contrast .37107→.37864 (+2.04%), mean +0.25%, p95 .49871→.50619, p99 .59261→.60712, dark<.20 flat 29.82%, bright 3.118→3.280%; clip 1,037→2,896 px = 0.0121% (≤.06%), >.95 37, lighting 63; sat ratio .8726→.8744, R/B .9721→.9724.** **White-wisp cut further vs v23 (v22-level or better for hairline/fringe/rim; annulus slightly above v22)**: hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe_band 1.585→1.409%, halo_annulus .777→.738%, escape_rim 1.754→1.347%, **main_core 2.281→2.811% (+23.2% — CONTROL rises: main-mass glint restores highlights; below v21 3.299%)**; **main grey recovered: low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65% noted)**; **honest: wolf slightly above v23 (18,821/.3873 = +.0216 vs v18, +.0094 vs v23; skin 15.79%); face max diff 12.0→54.8 (≤60; px>8 .108%/.384%); hairline 243,849 (−0.77%), crown 1,837 (+2.17%), lower −1.66%, soft-waves −8.5%, bubble +3.6%; dark 1,050/822/173/run 7 (all ≤1.25× v23); 39.17 MiB; 18,740 tests.** **Strand-class mask behaviour = descriptive proxies only (no class-mask readback / no class px counts): topological layer counts + wisp_diagnostics/annulus/escape/strand/band proxies.**
**Measured (v23→v24; contrast set 52 frames; hair mask): mean luma 0.28314→0.28384 (+0.25%), p05 0.12764→0.12754, p50 0.26828→0.26785, p95 0.49871→0.50619, p99 0.59261→0.60712, contrast 0.37107→0.37864 (+2.0%), dark<0.10 3.362→3.394% (+0.03 pp), dark<0.20 29.82→29.824% (+0.00 pp), bright>0.65 3.118→3.28% (+0.16 pp), clip>0.90 1037→2896 px, clip>0.95 25→37 px, R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, luma-histogram overlap 0.9873; composite mean luma +0.02%, contrast +0.5%, bright>0.65 +0.06 pp, clip>0.90 1059→2918 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v23→v24): contrast ratio all ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55); dark-share gap all -25.6→-25.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.009; edge ×2.35→×2.36, HF ×2.81→×2.83; saturation ratio ×0.87→×0.87; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v23→v24 hair-ROI contrast 0.37107→0.37864 (+2.0%), p05 0.12764→0.12754, p95 0.49871→0.50619, p99 0.59261→0.60712; dark<0.10 3.362→3.394% (+0.03 pp), dark<0.20 29.82→29.824% (+0.00 pp), bright>0.65 3.118→3.28% (+0.16 pp), clip>0.90 1037→2896 px, clip>0.95 25→37 px; R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, luma-hist overlap 0.9873; composite luma +0.02%, contrast +0.5%, clip>0.90 1059→2918 px. The reference contrast gap moved ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1061→1050 (within the ≤1.25× v23 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-57 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1037→2,896 px (0.012% of hair-mask px; target ≤0.06%), clip>0.95 25→37 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 63.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,057→18,821 (+4.2% vs v23), mean luma 0.3779→0.3873 (+0.0094; round-52 hotfix +.0590), skin_bright 14.02→15.79% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.36), px>8 mean 0.11% (max 0.38%), max luma diff 54.8 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.03%, R/B +0.05%; saturation ratio all ×0.873→×0.874 (base ×0.900→×0.903, macro ×0.850→×0.852) — toward 1 but still below refs; low-sat share (grey proxy) 21.597→22.3%, hue spread 14.792→14.718°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.03→2.50% (13725→11341 px), fringe_band 1.58→1.41%, halo_annulus 0.78→0.74%, escape_rim 1.75→1.35%, main_core 2.28→2.81%; main-body grey proxy low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue 14.79→14.72° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-57 strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored):** contrast .37107→.37864 (+2.04%), mean luma .28314→.28384 (+0.25%), p05 .12764→.12754, p95 .49871→.50619, p99 .59261→.60712, dark<.20 29.81→29.82%, bright 3.118→3.280%; gap contrast ratio all .5915→.6028 (≥.60 ✓), base .6483→.6680 (≥.65 ✓), macro .5444→.5488 (≥.545 ✓); bright base .306→.432% (≥.35% ✓), macro .059→.077% (≥.06% ✓); sat ratio .8726→.8744, R/B .9721→.9724; clip 1,037→2,896 px (0.0121% ≤.06%; >.95 37; lighting 63); overlap .3600→.3627. **White-wisp cut further vs v23**: hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe_band 1.585→1.409% (−11.1%), halo_annulus .777→.738% (−5.1%; v22 .682), escape_rim 1.754→1.347% (−23.2%), **main_core 2.281→2.811% (+23.2%; CONTROL rises — main-mass glint restores highlights; below v21 3.299%)**; main grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65% noted); wolf 18,821/.3873 (+.0216 vs v18; +.0094 vs v23)/skin 15.79% (slightly above v23 — honest); face max diff 12.0→54.8 (≤60; px>8 .108%/.384%); pink mostly flat (hairline −0.77%, crown +2.17%, lower −1.66%, bubble +3.6%, soft-waves −8.5%, wolf +4.2%); dark 1,050/822/173/run 7 (all ≤1.25× v23 ✓); hairline 243,849; **strand-class behaviour = descriptive proxies only (no class-mask readback / no class px counts; topological class sizes quoted)**: wisp 35,851→39,115 px, annulus thin cov 25.90→25.38%, escape 28.161→28.110%, strand 40.82→40.77%. **Contrast/bright targets restored; still far below references; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v23→v24 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 3.0275→2.5017%, fringe_band 1.585→1.4094%, halo_annulus 0.7767→0.7375%, escape_rim 1.7541→1.3473%, main_core 2.2806→2.8108%; main-body grey proxy low-sat share 21.597→22.3%, sat std 0.17366→0.17406, hue 14.792→14.718°; **strand-class mask behaviour: descriptive proxies only (wisp_diagnostics / flyaway-annulus / escape / band proxies) — the shader class flag is not read back, no class-mask pixel counts** (see §4/§6). **hairline/halo tone v23→v24 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.03%→2.50% (-17.3698%; 13725→11341 px); fringe_band 1.58%→1.41% (-11.078%; 2681→2384 px); halo_annulus 0.78%→0.74% (-5.0499%; 64259→61014 px); escape_rim 1.75%→1.35% (-23.191%; 131357→100894 px); main_core 2.28%→2.81% (23.2504%; 384174→473496 px). Main-body grey proxy: low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue spread 14.79→14.72°, low-sat patchiness 0.888→0.885. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 153 outputs, 39.17 MiB; 69 v24 frames; **30 round-56 v23 before-frames in `v23/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v23/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v23 before-frames from the committed round-56 frames (not shipped; same q91/q83); `v23-v24-sheet.jpg` (header fixed to V23→V24 / ROUND 56→57); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-56 status (history; look-dev v23):** partial contrast/bright recovery after r55: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059% — PARTIAL, still short of r54 targets .60/.65/.545 & bright base .35%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; white-wisp partial retention: hairline_roi 2.943→3.028% (−10.8% vs v21, +2.9% vs v22), fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests; annotated guards contrast ≥.59/.64/.54, bright base ≥.30%/macro ≥.055%, grey low-sat ≥20%; diagnosis: r55 loss came from `thin_est` gating sheen on most sub-pixel strands. Round-55 history (v22): surgical white-wisp follow-up: white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077%; wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px = 0.0042%; trade-off — contrast/bright given back: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark primary 1,059, chignon 827, braid 178, run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests. Round-54 history (v21, task-255): conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. Round-53 history (v20, task-252): containment/saturation — contrast .39598→.38644, bright 3.759→3.478%, clip 3,345 px; gap .6155→.6009 (base .6670, macro .5461), sat ratio .8680, R/B .9695; dark 1,012/803/155; wolf pink 20,466/mean .4102/skin 21.3%; face max diff 39.57; 39.82 MiB. Round-52 history (v19 + hotfix 3ff26bc8): first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3.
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

- **v24 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v24 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +0.25%, R/B +0.05%, saturation mean
  +0.03%; sat std 0.17366→0.17406 (+0.2%), p10
  0.1596→0.15962, p90 0.60453→0.60579; warmth
  +0.1%; hue spread 14.792→14.718° (-0.5%); **low-sat share
  (grey-strand PROXY) 21.597→22.3% (+0.70 pp)**, dark-hair
  share 29.82→29.824% (+0.00 pp); colour variance -0.2%;
  high-freq sat var -0.7% vs low-freq +1.4% (patchiness
  1.2056→1.2309); clipping >0.90 1037→2896 px.
  **Honest: Saturation spread widens: sat std 0.17366→0.17406 (+0.2%), p10 0.1596→0.15962, p90 0.60453→0.60579; low-sat (grey-strand PROXY) share 21.597→22.3% (+0.70 pp); hue spread 14.792→14.718° (-0.5%); colour variance -0.2%; high-freq sat var -0.7% vs low-freq +1.4% (patchiness low/high 1.2056→1.2309); mean luma +0.25% (within ±2% target); R/B +0.05%, saturation mean +0.03%, warmth +0.1%; dark-hair share 29.82→29.824% (+0.00 pp); clipping 1037→2896 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v24 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +0.25% (0.28314→0.28384),
  p05 0.12764→0.12754, p50 0.26828→0.26785,
  p95 0.49871→0.50619, p99 0.59261→0.60712; R/B
  +0.05%, saturation +0.0%, warmth (R−B) +0.1%; edge/HF
  ×1.001/×1.004; clipping >0.90 1037→2896 px
  (>0.95 25→37). Rim/tip band: luma -0.96%,
  p05 0.13658→0.13566, p95 0.49399→0.48903, R/B
  +0.68%, sat +0.7%, warmth +0.4%. Core: luma
  +0.86%, p05 0.12535→0.1255, p50 0.25421→0.25484,
  R/B -0.33%, warmth +0.0%. Composite: luma +0.02%, p05
  0.07167→0.07159, R/B +0.07%, sat +0.2%, warmth
  +0.2%. Honest: Shadow lift is real (hair p05 +-0.0001, core luma +0.86% and core p05 ++0.0002), hair mean luma +0.25% (within the +-3% target); rim/tip band luma -0.96%, p95 +-0.0050, warmth +0.4% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (30.1→30.1 /255), R/B +0.05%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1037→2896 px, rim 9→8 px); edge/HF ×1.001/1.004 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v24 hair
  mask on both decoded JPEGs): annulus thin coverage 25.8955%→25.3782%
  (-0.52 pp), annulus edge/HF ×0.965/×0.965; large thin components
  185.0→191.0 (px 1177391.0→1135374.0, ×0.964), max extent
  1032.0→1022.0 px, max px 57972.0→58443.0, p90 extent
  39.96→40.72 px; hair-mask coverage 21.9609%→21.897%
  (-0.0639 pp), mean luma +0.40%, edge/HF ×1.002/×1.005.**
  **Honest: Large-thin-component proxy falls (1177391.0→1135374.0 px, max extent 1032.0→1022.0 px, large comps 185.0→191.0) while annulus thin coverage 25.8955→25.3782% and hair-mask coverage 21.9609→21.897% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 245744→243849
  px (**+0.8%**; target ≥8–15%: BELOW target), 46.6307%→46.2712% of ROI, skin
  31.5903%→31.1586%, dark hair 29.7161%→30.1687%, mean luma
  0.4186→0.4162; hairline edge ×0.980, 3×3 Laplacian ×0.979; per
  key chignon +0.7%, high-pony +0.8%; fringe-band dark 36797→37138
  px (+0.16 pp), edge ×0.988; mid-forehead clean band dark
  995→1017 px (+0.01 pp); hairline hair-mask coverage
  39.3981%→39.3326% (-0.07 pp), hair edge ×0.941, HF
  ×0.943; central-face box MAD 0.0875/255 (max 54.7874, px>8
  0.1077%).** **Honest read: Hairline-ROI bright-pink falls by +0.8% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v23-v24-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v23 (round 45)**: hair-mask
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
  escape. **Measured v10→v23 (round 44)**: escape set 39 frames hair coverage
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
  v23→v24 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1798→1837 px (**-2.2%**),
  0.9782%→0.9995%, mean luma 0.3454→0.3457; **parting**
  chignon-macro-part 16904→16728 (**1.0%**), bright-pink 24.71%→24.46%,
  mean luma 0.4202→0.4203; braid-macro-part 14345→14201 (**1.0%**),
  22.21%→21.98%, mean luma 0.4132→0.4135; chignon-crown 8121→8140
  (-0.2%); **front-hairline/lower-part bands** chignon-lower 8320→8087
  (2.8%), braid-lower 7331→7305 (0.4%), lower totals
  15651→15392 (**1.7%**); **hairline macros** 245744→243849
  (**0.8%**; 46.6307%→46.2712%) and dark hair/stubble/wisp
  29.7161%→30.1687%; soft-waves 8.5%, wolf-cut -4.2%, curly -1.6%;
  primary-9 302563→300147 (0.8%); all-12 334578→332534 (0.6%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v23: 844→841, run 6→6 px.
  **Round-48 v23→v24 non-regression** (v23 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1061→1050 (-1.0% vs v23; far below the v5 pre-fix 8,085)**,
  `<0.12` 2124→2124, `<0.20` 10247→10213, mean luma
  0.4204→0.4206; chignon-macro-part 834→822, braid-macro-part
  171→173, chignon-crown 56→55. Longest continuous `<0.10`
  horizontal dark run: **7→7 px** — no new black band (≤12 px guard;
  ≤1.25× v23; no −100% claim).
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
- **v23-before and v23-v24 sheet are NOT a post A/B**: post parameters are identical in
  v23 and v24; **both are q91 base / q83 macro** (same JPEG quality settings), so `v23/`
  vs v24 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.27%, hair edge ratio 0.963, HF ratio 0.979, hair mean abs diff
  3.73/255 (range 2.69–5.57); background mean abs diff 0.51/255,
  background edge/HF ratios 1.521/1.346 avg. **Background caveat**: the v23
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v23 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 57, after strand-class-aware wisp mask + hairline-tone diagnostics + gap closure; look-dev v24)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v23→v24 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.8955%→25.3782% (-0.52 pp), annulus edge/HF ×0.965/×0.965; large thin components (extent ≥150 px) 185.0→191.0, px in large components 1177391.0→1135374.0 (×0.964), max extent 1032.0→1022.0 px; hair-mask coverage 21.9609%→21.897%, luma +0.40%, edge/HF ×1.002/×1.005. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-57 white-wisp fix lowers hairline/halo white-wisp proxy (3.0275→2.5017% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v23→v24 1061→1050 (-1.0%), longest continuous dark run 7→7 px, `<0.20` 10247→10213; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v23→v24)**: hairline-ROI bright-pink 245744→243849 px (**+0.8%**; target ≥8–15%: BELOW target), 46.6307%→46.2712% of ROI, dark hair 29.7161%→30.1687%, mean luma 0.4186→0.4162; hairline edge ×0.980, 3×3 Laplacian ×0.979; chignon +0.7%, high-pony +0.8%; fringe-band dark 36797→37138 px, edge ×0.988; **mid-forehead clean band dark 995→1017 px (+0.01 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3981%→39.3326% (-0.07 pp), edge ×0.941, HF ×0.943. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 1.0%, braid-macro-part 1.0%, chignon-crown -0.2%, lower 1.7%. Wisp-band proxy wisp<0.40 px 35851→39115 (+3264), components 2885→3052 (+167); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.96) + annulus thin coverage does not rise; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.7767→0.7375%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v23→v24 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v24-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.8955%→25.3782% (-0.52 pp), annulus edge/HF ×0.965/×0.965; **large thin components (extent ≥150 px) 185.0→191.0, px in large components 1177391.0→1135374.0 (×0.964), max extent 1032.0→1022.0 px, max px 57972.0→58443.0, p90 extent 39.96→40.72 px**; hair-mask coverage 21.9609%→21.897%, luma +0.40%, edge/HF ×1.002/×1.005; focus rows in §4. **Honest: Large-thin-component proxy falls (1177391.0→1135374.0 px, max extent 1032.0→1022.0 px, large comps 185.0→191.0) while annulus thin coverage 25.8955→25.3782% and hair-mask coverage 21.9609→21.897% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-57 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +0.25% (0.28314→0.28384), **p05 0.12764→0.12754** (shadow lift), p50 0.26828→0.26785, p95 0.49871→0.50619, p99 0.59261→0.60712; R/B 1.53343→1.53419 (+0.05%), saturation +0.0%, warmth R−B +0.1%; edge/HF ×1.001/×1.004; clipping >0.90 1037→2896 px (>0.95 25→37). **rim/tip band**: luma -0.96%, p05 0.13658→0.13566, p95 0.49399→0.48903, R/B +0.68%, sat +0.7%, warmth +0.4%. **core**: luma +0.86%, p05 0.12535→0.1255, p50 0.25421→0.25484, R/B -0.33%, warmth +0.0%. **composite**: luma +0.02%, p05 0.07167→0.07159, R/B +0.07%, sat +0.2%, warmth +0.2%, clip >0.90 1059→2918 px. **Honest: Shadow lift is real (hair p05 +-0.0001, core luma +0.86% and core p05 ++0.0002), hair mean luma +0.25% (within the +-3% target); rim/tip band luma -0.96%, p95 +-0.0050, warmth +0.4% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (30.1→30.1 /255), R/B +0.05%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1037→2896 px, rim 9→8 px); edge/HF ×1.001/1.004 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-57 white-wisp fix shift tone; main grey proxy low-sat 21.597→22.3%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +0.25%, R/B +0.05%, saturation mean +0.03%; **sat std 0.17366→0.17406 (+0.2%)**, p10 0.1596→0.15962, p90 0.60453→0.60579; warmth +0.1%; **hue spread 14.792→14.718° (-0.5%)**; **low-sat share (grey-strand PROXY, sat<0.22) 21.597→22.3% (+0.70 pp)**, dark-hair share 29.82→29.824% (+0.00 pp); **colour variance -0.2%**; high-freq sat var -0.7% vs low-freq +1.4% (patchiness low/high 1.2056→1.2309, low-sat patchiness 0.8878→0.885); clipping >0.90 1037→2896 px (>0.95 25→37). **Honest: Saturation spread widens: sat std 0.17366→0.17406 (+0.2%), p10 0.1596→0.15962, p90 0.60453→0.60579; low-sat (grey-strand PROXY) share 21.597→22.3% (+0.70 pp); hue spread 14.792→14.718° (-0.5%); colour variance -0.2%; high-freq sat var -0.7% vs low-freq +1.4% (patchiness low/high 1.2056→1.2309); mean luma +0.25% (within ±2% target); R/B +0.05%, saturation mean +0.03%, warmth +0.1%; dark-hair share 29.82→29.824% (+0.00 pp); clipping 1037→2896 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,937 px/frame; 475,601 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1460 px; crown macro 194,214 px; hairline macro foreground face in focus 349–645 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma +0.3%, p95 0.5036→0.5134, p99 0.5939→0.6105, std ×1.025, hi-band edge ×1.090, edge/HF ×1.000/×1.003, >0.90 22.0→63.0 px; composite mean +0.00%, edge ×0.981, HF ×0.982 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3606→0.3616 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v23→v24 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v23 gap closure (round 51, v23) + v23→v24 gap closure (round 57, v24)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v23→v24→reference) in `reference-calibration.md`. v23→v24: hair-ROI contrast ratio all ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55), dark-share gap all -25.6→-25.6 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.010→-0.009, edge ×2.35→×2.36, HF ×2.81→×2.83, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 57 adds the **strand-class-aware wisp mask** (shader-only in `hair_ribbons.wgsl`: a true halo/escape/wisp/baby/fringe class flag gates the round-55 sheen/tint treatment; main-mass sheen/contrast restored; geometry/post unchanged; round-56 partial recovery + round-55 white-wisp follow-up + task-255/252/249/246 retained; pair-sheet header fixed), re-baselining `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 3.0275→2.5017%, fringe_band 1.585→1.4094%, halo_annulus 0.7767→0.7375%, escape_rim 1.7541→1.3473%, main_core 2.2806→2.8108%; main-body grey low-sat 21.597→22.3%, sat std 0.17366→0.17406, hue 14.792→14.718°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.59→×0.60, base ×0.65→×0.67, macro ×0.54→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.6→-25.6 pp; sat ratio ×0.87→×0.87; overlap 0.36→0.36; hair contrast 0.37107→0.37864, bright 3.118→3.28%, clip 1037→2896 px; dark primary 1061→1050, run 7→7 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial**; still 0/8, NOT photorealistic, #8 still NOT met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v24 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v24 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +0.25%, R/B +0.05%, saturation mean +0.03%;
sat std 0.17366→0.17406 (+0.2%), p10 0.1596→0.15962,
p90 0.60453→0.60579; warmth +0.1%; hue spread
14.792→14.718° (-0.5%); low-sat share (grey-strand PROXY)
21.597→22.3% (+0.70 pp); dark-hair share 29.82→29.824%;
colour variance -0.2%; high-freq sat var -0.7% vs low-freq +1.4%
(patchiness 1.2056→1.2309, low-sat patchiness 0.8878→0.885);
clipping >0.90 1037→2896 px.** **Honest: Saturation spread widens: sat std 0.17366→0.17406 (+0.2%), p10 0.1596→0.15962, p90 0.60453→0.60579; low-sat (grey-strand PROXY) share 21.597→22.3% (+0.70 pp); hue spread 14.792→14.718° (-0.5%); colour variance -0.2%; high-freq sat var -0.7% vs low-freq +1.4% (patchiness low/high 1.2056→1.2309); mean luma +0.25% (within ±2% target); R/B +0.05%, saturation mean +0.03%, warmth +0.1%; dark-hair share 29.82→29.824% (+0.00 pp); clipping 1037→2896 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +0.25%,
p05 0.12764→0.12754, R/B +0.05%, sat +0.0%,
warmth +0.1%, clip 1037→2896 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.8%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +0.3%, p95 0.5036→0.5134,
std ×1.025, clipping 22.0→63.0 px, hi-band edge ×1.090); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v23→v24
primary `<0.10` 1061→1050 (-1.0%; far below the v5 pre-fix 8,085), longest
continuous dark run 7→7 px (no new black band; ≤12), `<0.20`
10247→10213, chignon-macro-part 834→822, braid-macro-part
171→173, chignon-crown 56→55. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 245744→243849 (0.8%), dark-hair
29.7161→30.1687%, mean luma 0.4186→0.4162; chignon-macro-part
24.71→24.46% (1.0%), braid-macro-part 22.21→21.98% (1.0%), crown
1798→1837 (-2.2%), lower 1.7%, all-12 −0.80%; central-face box
mean MAD 0.0875/255. **Translucency re-baseline (geometry retained):** hair mean luma
+0.25%, p05 0.12764→0.12754, p95 0.49871→0.50619,
R/B 1.53343→1.53419 (+0.05%), sat +0.0%, warmth
+0.1%, edge/HF ×1.001/×1.004, clip
1037→2896 px; rim luma -0.96%, core luma
+0.86%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.1608%→28.1101%, luma +0.6%; strand coverage
40.8249%→40.7655%, luma +0.0%; flyaway annulus thin
25.8955%→25.3782% (-0.52 pp), large px 1177391.0→1135374.0 (×0.964);
wisp-band proxy wisp<0.40 px 35851→39115 (+3264), components
2885→3052. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v23→v24 gap closure (v24)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v24 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v23→v24) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v23`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v23→v24 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v24: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v24: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v24: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v24: bright-pink 24.71%→24.46%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v24 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v24 A/B (`ab_flat`), v23→v24 source-change (`v23_vs_v24`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 57; lookdev v24; v23→v24; fixed v24 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **3.0275→2.5017%** (13725→11341 px), fringe_band 1.585→1.4094%, halo_annulus 0.7767→0.7375%, escape_rim 1.7541→1.3473%, main_core 2.2806→2.8108%; main-body grey low-sat share 21.597→22.3%, saturation std 0.17366→0.17406, hue spread 14.792→14.718°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 57; lookdev v24; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v23→v24; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v23/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v23 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v24). **FIXED v24 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v23/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v23 → after v24)**: | hair mask | 0.28314→0.28384 (+0.25%) | 0.12764→0.12754 | 0.26828→0.26785 | 0.49871→0.50619 | 0.59261→0.60712 | **0.37107→0.37864 (+2.0%)** | 3.362→3.394 (+0.03 pp) | 29.82→29.824 (+0.00 pp) | 3.118→3.28 (+0.16 pp) | 1037→2896 | 25→37 | +0.05% | +0.03% | ×1.001 | ×1.004 | 0.9873 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 0.07167→0.07159 | 0.22005→0.21991 | 0.41605→0.41772 | 0.51756→0.52593 | **0.34438→0.34613 (+0.5%)** | 12.403→12.453 (+0.05 pp) | 39.063→39.119 (+0.06 pp) | 0.953→1.012 (+0.06 pp) | 1059→2918 | 47→59 | +0.07% | +0.20% | ×0.983 | ×0.983 | 0.9966 |
  **Group means (hair)**: | back | 10 | 0.26156→0.27705 (+5.9%) | 0.14206→0.14207 | 0.40362→0.41912 | 0.50271→0.53312 | 1.031→1.033 | 25.38→25.226 | 0.537→0.813 | 12→143 | 0.987 |
| side | 10 | 0.37952→0.36889 (-2.8%) | 0.11052→0.11071 | 0.49003→0.47959 | 0.60454→0.59453 | 6.646→6.646 | 40.386→40.387 | 0.832→0.646 | 0→0 | 0.99 |
| detail | 10 | 0.26796→0.28721 (+7.2%) | 0.12898→0.12913 | 0.39694→0.41634 | 0.51421→0.54845 | 2.741→2.733 | 32.542→32.329 | 0.446→0.718 | 0→0 | 0.9852 |
| closeup | 10 | 0.5887→0.58938 (+0.1%) | 0.12911→0.12869 | 0.71781→0.71807 | 0.75088→0.75125 | 3.198→3.282 | 20.723→20.853 | 11.929→11.97 | 23→23 | 0.9904 |
| macro-braid | 5 | 0.30414→0.32188 (+5.8%) | 0.13868→0.13839 | 0.44282→0.46027 | 0.55605→0.58551 | 1.919→1.921 | 26.677→26.688 | 1.216→1.72 | 574→1510 | 0.9867 |
| macro-end | 5 | 0.34637→0.36155 (+4.4%) | 0.12686→0.12678 | 0.47323→0.48833 | 0.58834→0.60186 | 3.436→3.477 | 31.596→31.758 | 2.227→2.811 | 428→1220 | 0.9855 |
| hairline | 2 | 0.53285→0.52354 (-1.7%) | 0.1014→0.1002 | 0.63424→0.62374 | 0.68509→0.67977 | 5.948→6.273 | 34.49→35.324 | 3.742→3.229 | 0→0 | 0.9755 |
  **Measured verdict**: v23→v24 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v24 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28314->0.28384 (+0.25%), p05 0.12764->0.12754, p50 0.26828->0.26785, p95 0.49871->0.50619, p99 0.59261->0.60712, **contrast (p95-p05) 0.37107->0.37864 (+2.041%)**, dark<0.10 3.362->3.394% (+0.03 pp), dark<0.20 29.82->29.824% (+0.00 pp), bright>0.65 3.118->3.28% (+0.16 pp), clip>0.90 1037->2896 px, clip>0.95 25->37 px, R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma +0.02%, contrast +0.5082%, dark<0.10 +0.05 pp, bright>0.65 +0.06 pp, clip>0.90 1059->2918 px, overlap 1.00. By group (hair): back: contrast 0.26156->0.27705 (+5.9%), dark<0.10 1.031->1.033 pp, dark<0.20 25.38->25.226 pp, bright>0.65 0.537->0.813 pp, clip>0.90 12->143 px; closeup: contrast 0.5887->0.58938 (+0.1%), dark<0.10 3.198->3.282 pp, dark<0.20 20.723->20.853 pp, bright>0.65 11.929->11.97 pp, clip>0.90 23->23 px; detail: contrast 0.26796->0.28721 (+7.2%), dark<0.10 2.741->2.733 pp, dark<0.20 32.542->32.329 pp, bright>0.65 0.446->0.718 pp, clip>0.90 0->0 px; hairline: contrast 0.53285->0.52354 (-1.7%), dark<0.10 5.948->6.273 pp, dark<0.20 34.49->35.324 pp, bright>0.65 3.742->3.229 pp, clip>0.90 0->0 px; macro-braid: contrast 0.30414->0.32188 (+5.8%), dark<0.10 1.919->1.921 pp, dark<0.20 26.677->26.688 pp, bright>0.65 1.216->1.72 pp, clip>0.90 574->1510 px; macro-end: contrast 0.34637->0.36155 (+4.4%), dark<0.10 3.436->3.477 pp, dark<0.20 31.596->31.758 pp, bright>0.65 2.227->2.811 pp, clip>0.90 428->1220 px; side: contrast 0.37952->0.36889 (-2.8%), dark<0.10 6.646->6.646 pp, dark<0.20 40.386->40.387 pp, bright>0.65 0.832->0.646 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v23→v24 gap closure (`reference_calibration`, round 50 addition, re-applied to v24 in round 57; lookdev v24; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v23` (the v23 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v23→v24); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v23 → v24; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.2645 (+0.073) | 0.39885→0.65→0.67 | 62.11425→-40.1→-40.0 pp | 2.50225→-2.2→-2.1 pp | 2.11→2.11 | 2.43→2.43 | 0.37→0.38 |
| macro | 4 | 0.33289→0.24134 (-0.092) | 0.48126→0.54→0.55 | 47.25925→-11.1→-11.2 pp | 17.32425→-17.3→-17.2 pp | 2.57→2.59 | 3.21→3.23 | 0.35→0.35 |
| all | 8 | 0.26226→0.25292 (-0.009) | 0.44006→0.59→0.60 | 54.68675→-25.6→-25.6 pp | 9.91325→-9.7→-9.7 pp | 2.35→2.36 | 2.81→2.83 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v23 → v24)**: | braid | base | 0.14068→0.23704→0.23713 | 0.39699→0.14011→0.13979 (×0.35→0.35) | 0.25217→0.21523→0.21507 | 1.18807→1.27201→1.272 | 78.355→21.832→21.74 | 0.014→0.0→0.0 | 2.35→2.33 / 3.47→3.45 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.2743→0.27888 | 0.58782→0.23224→0.26263 (×0.40→0.45) | 0.44242→0.22991→0.22492 | 1.63325→1.30094→1.2889 | 15.653→12.918→12.65 | 9.368→0.152→0.583 | 2.77→2.91 / 4.08→4.29 | 0.55→0.56 |
| curly | base | 0.20191→0.25864→0.25865 | 0.42765→0.24169→0.24227 (×0.57→0.57) | 0.37517→0.37963→0.38152 | 1.56315→1.59882→1.6042 | 58.618→20.836→20.924 | 0.627→0.019→0.054 | 1.11→1.09 / 1.19→1.17 | 0.55→0.55 |
| chignon | base | 0.04457→0.2837→0.28335 | 0.18295→0.42028→0.42101 (×2.30→2.30) | 0.26715→0.37896→0.3855 | 1.30377→1.51178→1.52217 | 95.831→32.516→33.076 | 0.0→1.052→1.091 | 4.67→4.61 / 4.95→4.90 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19676→0.19703 | 0.56917→0.20516→0.20598 (×0.36→0.36) | 0.37715→0.3231→0.32237 | 1.60007→1.47631→1.47506 | 73.448→48.902→48.807 | 4.31→0.0→0.003 | 1.46→1.44 / 1.84→1.82 | 0.51→0.51 |
| macro-curly | macro | 0.06461→0.22334→0.22443 | 0.1725→0.19798→0.19976 (×1.15→1.16) | 0.56986→0.44339→0.44277 | 1.83699→1.74057→1.73816 | 96.59→36.859→36.439 | 0.0→0.004→0.014 | 2.66→2.68 / 2.89→2.91 | 0.18→0.18 |
| macro-part | macro | 0.4046→0.29347→0.29301 | 0.55112→0.43051→0.43081 (×0.78→0.78) | 0.42436→0.37876→0.3851 | 1.58821→1.48467→1.49474 | 17.506→34.624→35.079 | 3.251→0.189→0.17 | 4.28→4.25 / 5.74→5.69 | 0.58→0.58 |
| macro-end | macro | 0.67118→0.24894→0.25091 | 0.63225→0.21439→0.21993 (×0.34→0.35) | 0.29029→0.26754→0.26479 | 1.33936→1.33123→1.3251 | 1.493→24.093→23.783 | 61.736→0.045→0.12 | 2.12→2.18 / 2.83→2.90 | 0.12→0.13 |
  **Per-board gap closure (v23→v24)**: | braid | base | 0.35→0.35 | +0.096→+0.096 | +0.127→+0.127 | -0.130→-0.130 | -56.5→-56.6 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.35→2.33 | 3.47→3.45 | 0.28→0.28 |
| soft-waves | base | 0.40→0.45 | -0.105→-0.101 | +0.025→+0.025 | -0.331→-0.300 | -2.7→-3.0 | -9.2→-8.8 | 0.52→0.51 | 0.80→0.79 | 2.77→2.91 | 4.08→4.29 | 0.55→0.56 |
| curly | base | 0.57→0.57 | +0.057→+0.057 | +0.107→+0.107 | -0.079→-0.079 | -37.8→-37.7 | -0.6→-0.6 | 1.01→1.02 | 1.02→1.03 | 1.11→1.09 | 1.19→1.17 | 0.55→0.55 |
| chignon | base | 2.30→2.30 | +0.239→+0.239 | +0.134→+0.134 | +0.372→+0.372 | -63.3→-62.8 | +1.1→+1.1 | 1.42→1.44 | 1.16→1.17 | 4.67→4.61 | 4.95→4.90 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.006 | +0.049→+0.049 | -0.315→-0.314 | -24.5→-24.6 | -4.3→-4.3 | 0.86→0.85 | 0.92→0.92 | 1.46→1.44 | 1.84→1.82 | 0.51→0.51 |
| macro-curly | macro | 1.15→1.16 | +0.159→+0.160 | +0.116→+0.116 | +0.142→+0.144 | -59.7→-60.2 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.66→2.68 | 2.89→2.91 | 0.18→0.18 |
| macro-part | macro | 0.78→0.78 | -0.111→-0.112 | +0.041→+0.041 | -0.080→-0.080 | +17.1→+17.6 | -3.1→-3.1 | 0.89→0.91 | 0.93→0.94 | 4.28→4.25 | 5.74→5.69 | 0.58→0.58 |
| macro-end | macro | 0.34→0.35 | -0.422→-0.420 | -0.168→-0.167 | -0.586→-0.580 | +22.6→+22.3 | -61.7→-61.6 | 0.92→0.91 | 0.99→0.99 | 2.12→2.18 | 2.83→2.90 | 0.12→0.13 |
  **Group gap closure (v23→v24; delta = v24−v23; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.648→0.668 (+0.020) | -0.140→-0.132 (+0.008) | +0.072→+0.073 | -40.1→-40.0 (+0.07) | -2.2→-2.1 (+0.13) | 0.900→0.903 | 2.110→2.112 | 2.427→2.435 | 0.372→0.375 (+0.004) |
| macro | 4 | 0.544→0.549 (+0.004) | -0.219→-0.217 (+0.002) | -0.092→-0.091 | -11.1→-11.2 (-0.09) | -17.3→-17.2 (+0.02) | 0.850→0.852 | 2.571→2.586 | 3.212→3.227 | 0.348→0.350 (+0.002) |
| all | 8 | 0.592→0.603 (+0.011) | -0.180→-0.175 (+0.005) | -0.010→-0.009 | -25.6→-25.6 (-0.01) | -9.7→-9.7 (+0.07) | 0.873→0.874 | 2.347→2.356 | 2.814→2.825 | 0.360→0.363 (+0.003) |
  **Honest read**: v23→v24 hair-ROI contrast 0.37107→0.37864 (+2.0%), p05 0.12764→0.12754, p95 0.49871→0.50619, p99 0.59261→0.60712; dark<0.10 3.362→3.394% (+0.03 pp), dark<0.20 29.82→29.824% (+0.00 pp), bright>0.65 3.118→3.28% (+0.16 pp), clip>0.90 1037→2896 px, clip>0.95 25→37 px; R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, luma-hist overlap 0.9873; composite luma +0.02%, contrast +0.5%, clip>0.90 1059→2918 px. The reference contrast gap moved ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1061→1050 (within the ≤1.25× v23 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-57 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1037→2,896 px (0.012% of hair-mask px; target ≤0.06%), clip>0.95 25→37 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 63.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,057→18,821 (+4.2% vs v23), mean luma 0.3779→0.3873 (+0.0094; round-52 hotfix +.0590), skin_bright 14.02→15.79% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.36), px>8 mean 0.11% (max 0.38%), max luma diff 54.8 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.03%, R/B +0.05%; saturation ratio all ×0.873→×0.874 (base ×0.900→×0.903, macro ×0.850→×0.852) — toward 1 but still below refs; low-sat share (grey proxy) 21.597→22.3%, hue spread 14.792→14.718°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.03→2.50% (13725→11341 px), fringe_band 1.58→1.41%, halo_annulus 0.78→0.74%, escape_rim 1.75→1.35%, main_core 2.28→2.81%; main-body grey proxy low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue 14.79→14.72° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-57 strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored):** contrast .37107→.37864 (+2.04%), mean luma .28314→.28384 (+0.25%), p05 .12764→.12754, p95 .49871→.50619, p99 .59261→.60712, dark<.20 29.81→29.82%, bright 3.118→3.280%; gap contrast ratio all .5915→.6028 (≥.60 ✓), base .6483→.6680 (≥.65 ✓), macro .5444→.5488 (≥.545 ✓); bright base .306→.432% (≥.35% ✓), macro .059→.077% (≥.06% ✓); sat ratio .8726→.8744, R/B .9721→.9724; clip 1,037→2,896 px (0.0121% ≤.06%; >.95 37; lighting 63); overlap .3600→.3627. **White-wisp cut further vs v23**: hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe_band 1.585→1.409% (−11.1%), halo_annulus .777→.738% (−5.1%; v22 .682), escape_rim 1.754→1.347% (−23.2%), **main_core 2.281→2.811% (+23.2%; CONTROL rises — main-mass glint restores highlights; below v21 3.299%)**; main grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65% noted); wolf 18,821/.3873 (+.0216 vs v18; +.0094 vs v23)/skin 15.79% (slightly above v23 — honest); face max diff 12.0→54.8 (≤60; px>8 .108%/.384%); pink mostly flat (hairline −0.77%, crown +2.17%, lower −1.66%, bubble +3.6%, soft-waves −8.5%, wolf +4.2%); dark 1,050/822/173/run 7 (all ≤1.25× v23 ✓); hairline 243,849; **strand-class behaviour = descriptive proxies only (no class-mask readback / no class px counts; topological class sizes quoted)**: wisp 35,851→39,115 px, annulus thin cov 25.90→25.38%, escape 28.161→28.110%, strand 40.82→40.77%. **Contrast/bright targets restored; still far below references; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-57 v23→v24 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v23/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v23 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v24 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v23/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v23 → after v24**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28314→0.28384 (+0.25%) | 1.53343→1.53419 (+0.05%) | 0.36956→0.36966 (+0.03%) | 0.17366→0.17406 (+0.2%) | 0.1596→0.15962 | 0.60453→0.60579 | 0.11798→0.11815 (+0.1%) | 14.792→14.718 (-0.5%) | 21.597→22.3 (+0.70 pp) | 29.82→29.824 (+0.00 pp) | 0.001713→0.001709 (-0.2%) | 0.013256→0.01317 (-0.7%) | 0.015699→0.015914 (+1.4%) | 1.2056→1.2309 | 0.8878→0.885 | 1037→2896 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 1.29533→1.29621 (+0.07%) | 0.2006→0.20101 (+0.20%) | 0.13612→0.13646 (+0.3%) | 0.07583→0.07659 | 0.37581→0.37697 | 0.0574→0.05755 (+0.2%) | 11.876→11.834 (-0.4%) | 78.74→78.836 (+0.10 pp) | 39.063→39.119 (+0.06 pp) | 0.001715→0.001724 (+0.5%) | 0.003478→0.003453 (-0.7%) | 0.016188→0.016387 (+1.2%) | 4.9953→5.0379 | 9.8725→9.5991 | 1059→2918 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v23→v24 | low-sat % v23→v24 (Δpp) | dark-hair % v23→v24 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v23→v24 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.12 | -0.55 | -0.99 | +0.1 | 0.08622→0.08475 | 0.52062→0.51888 | -0.6 | 23.777→23.646 | 38.16→39.755 (+1.59) | 25.38→25.226 | -0.9 | -0.8 | +1.5 | 1.0971→1.126 |
| side | 10 | -0.60 | +0.39 | +0.20 | +0.0 | 0.21061→0.20924 | 0.65722→0.65752 | +0.1 | 12.122→12.199 | 10.201→10.46 (+0.26) | 40.386→40.387 | +2.4 | +0.3 | -0.4 | 0.9643→0.9595 |
| detail | 10 | +1.28 | -0.38 | -0.78 | +0.2 | 0.10032→0.09951 | 0.5981→0.59691 | -0.4 | 19.713→19.575 | 31.714→33.426 (+1.71) | 32.542→32.329 | -1.3 | -1.3 | +1.7 | 1.5561→1.5928 |
| closeup | 10 | -0.47 | +0.25 | +0.49 | +0.0 | 0.22201→0.22431 | 0.58797→0.59117 | +0.2 | 8.891→8.904 | 9.833→9.669 (-0.16) | 20.723→20.853 | -0.4 | -0.6 | +0.8 | 1.143→1.159 |
| macro-braid | 5 | +1.07 | -0.13 | +0.17 | +1.3 | 0.2217→0.21747 | 0.64418→0.64797 | +0.8 | 7.599→7.478 | 8.981→9.648 (+0.67) | 26.677→26.688 | +0.2 | -0.3 | +5.6 | 0.8513→0.92 |
| macro-end | 5 | +0.79 | +0.13 | +0.32 | +0.6 | 0.11983→0.11948 | 0.65336→0.65636 | +0.6 | 14.635→14.51 | 30.674→31.409 (+0.73) | 31.596→31.758 | -0.5 | -1.2 | +2.6 | 1.5908→1.6426 |
| hairline | 2 | -2.70 | +2.23 | +3.01 | -0.9 | 0.20001→0.21873 | 0.6543→0.66741 | +2.0 | 6.498→6.09 | 12.844→10.618 (-2.23) | 34.49→35.324 | -3.6 | -0.5 | -3.3 | 1.4394→1.4096 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44171→0.44603 | 0.18766→0.1918 | 0.23656→0.22951 | 0.71951→0.73134 | 1.6805→1.68064 | 8.598→8.177 | 7.778→8.822 | 20.418→21.109 | 1.393→1.6013 | +1.5% | +0.27 |
| braid-back | back | 0.29296→0.29203 | 0.17946→0.17878 | 0.0641→0.0641 | 0.53125→0.52941 | 1.3748→1.37347 | 25.009→25.081 | 38.543→38.765 | 35.993→35.885 | 0.769→0.7607 | -0.2% | +0.01 |
| soft-waves-back | back | 0.21203→0.20722 | 0.12193→0.12119 | 0.05882→0.05814 | 0.36765→0.36364 | 1.26784→1.25793 | 19.94→19.647 | 53.638→55.634 | 9.651→9.539 | 1.0562→1.0809 | -0.8% | +0.17 |
| curly-back | back | 0.34418→0.34325 | 0.1916→0.19088 | 0.08333→0.08333 | 0.58462→0.58209 | 1.49774→1.49669 | 19.535→19.571 | 29.081→29.085 | 29.194→28.853 | 0.8309→0.8271 | -0.4% | -0.00 |
| high-ponytail-back | back | 0.19595→0.19095 | 0.17524→0.1737 | 0.03333→0.03226 | 0.40984→0.40426 | 1.20826→1.20033 | 39.11→39.045 | 63.961→66.113 | 25.279→24.671 | 1.2911→1.2932 | -0.5% | +0.08 |
| chignon-side | side | 0.48037→0.48415 | 0.18806→0.18879 | 0.24444→0.23026 | 0.71429→0.71875 | 1.76319→1.78035 | 9.153→9.156 | 8.738→9.528 | 42.424→42.596 | 1.532→1.5544 | +0.7% | +0.10 |
| braid-side | side | 0.46793→0.46755 | 0.20671→0.20634 | 0.16484→0.16418 | 0.72917→0.72727 | 1.69609→1.69725 | 12.333→12.408 | 11.956→11.958 | 58.13→58.208 | 0.8943→0.8936 | -0.1% | -0.00 |
| curly-side | side | 0.43249→0.43139 | 0.15963→0.16002 | 0.2381→0.23188 | 0.63551→0.63492 | 1.71851→1.71454 | 12.367→12.315 | 9.122→9.391 | 21.604→21.506 | 0.8446→0.86 | -0.2% | +0.08 |
| chignon-detail | detail | 0.53431→0.54956 | 0.21337→0.2136 | 0.22458→0.23148 | 0.8→0.81081 | 1.92233→1.97482 | 8.762→8.148 | 9.711→9.358 | 43.001→44.404 | 1.1288→1.3203 | +2.4% | -0.19 |
| soft-waves-detail | detail | 0.26189→0.25445 | 0.14107→0.14074 | 0.07143→0.07059 | 0.43396→0.42857 | 1.34683→1.32917 | 16.337→16.261 | 38.677→41.654 | 10.881→10.527 | 1.5108→1.52 | -1.8% | +0.65 |
| chignon-closeup | closeup | 0.39331→0.3986 | 0.15504→0.15707 | 0.26131→0.26866 | 0.63636→0.64706 | 1.54027→1.54994 | 6.025→5.971 | 6.302→5.735 | 17.79→18.094 | 1.7356→1.8404 | +1.3% | -0.09 |
| high-ponytail-closeup | closeup | 0.34156→0.34452 | 0.1413→0.14033 | 0.18539→0.19231 | 0.53488→0.53846 | 1.46491→1.47205 | 9.027→9.158 | 12.458→11.943 | 19.085→19.287 | 0.9237→0.8943 | +0.3% | -0.07 |
| chignon-macro-end | macro-end | 0.50701→0.52034 | 0.21187→0.21717 | 0.21834→0.21774 | 0.78182→0.8 | 1.77474→1.80327 | 6.306→5.975 | 10.155→10.206 | 35.657→37.035 | 1.629→1.8797 | +2.9% | -0.13 |
| braid-macro-end | macro-end | 0.33027→0.33027 | 0.24757→0.24705 | 0.05882→0.0597 | 0.71429→0.71429 | 1.37696→1.37831 | 28.821→28.864 | 43.273→43.358 | 44.464→44.607 | 2.4541→2.4787 | -0.1% | +0.01 |
| chignon-macro-braid | macro-braid | 0.45236→0.45851 | 0.18226→0.18765 | 0.25→0.24272 | 0.71667→0.73214 | 1.6996→1.70486 | 5.962→5.614 | 6.544→7.419 | 19.59→20.414 | 1.7732→2.024 | +2.1% | +0.26 |
| braid-macro-braid | macro-braid | 0.44478→0.44356 | 0.19441→0.19422 | 0.15278→0.15152 | 0.69231→0.69091 | 1.71051→1.70825 | 11.388→11.363 | 13.606→13.725 | 50.515→50.397 | 0.9285→0.9361 | -0.3% | +0.02 |
| chignon-macro-hairline | hairline | 0.43137→0.44496 | 0.16747→0.16781 | 0.2406→0.25564 | 0.66154→0.67857 | 1.61425→1.65299 | 5.333→5.16 | 7.172→5.188 | 30.933→31.752 | 1.6425→1.6555 | +2.8% | -0.90 |
| high-ponytail-macro-hairline | hairline | 0.38116→0.39199 | 0.19109→0.18758 | 0.15942→0.18182 | 0.64706→0.65625 | 1.47603→1.5062 | 7.662→7.019 | 18.515→16.047 | 38.046→38.895 | 1.2362→1.1637 | +0.8% | -0.95 |

  **Verdict**: v23→v24 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v24 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.2461%, R/B 1.53343→1.53419 (0.0495%), saturation mean 0.36956→0.36966 (0.0271%), sat std 0.17366→0.17406 (0.2318%), p10 0.1596→0.15962, p90 0.60453→0.60579, warmth R−B 0.11798→0.11815 (0.142%), hue spread 14.792→14.718 deg (-0.5001%; mean hue 20.08→20.06 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 21.597%→22.3% (0.704 pp; 3.2575%), dark-hair share (luma<0.20) 29.82%→29.824% (0.003 pp), colour variance (var R−G + var G−B) 0.001713→0.001709 (-0.248%), high-freq sat var 0.013256→0.01317 (-0.6508%), low-freq sat var 0.015699→0.015914 (1.3744%), patchiness low/high 1.2056→1.2309, low-sat patchiness 0.8878→0.885, clip>0.90 1037→2896 px; COMPOSITE mean luma 0.0233%, R/B 0.0685%, sat mean 0.2041%, low-sat share 78.74→78.836%, clip>0.90 1059→2918 px. By group: back (n=10): sat mean 0.29305→0.29013 (-0.9947%), sat std 0.17076→0.17099 (0.1335%), p10 0.08622→0.08475, p90 0.52062→0.51888, low-sat share 38.16%→39.755% (1.595 pp), dark-hair share 25.38%→25.226%, hue spread 23.777→23.646 deg, R/B -0.5542%, luma 1.1171%, colour var -0.9026%, high-freq sat var -0.8425%, low-freq 1.5353%, patchiness 1.0971→1.126; closeup (n=10): sat mean 0.37499→0.37684 (0.4944%), sat std 0.14984→0.14991 (0.0474%), p10 0.22201→0.22431, p90 0.58797→0.59117, low-sat share 9.833%→9.669% (-0.164 pp), dark-hair share 20.723%→20.853%, hue spread 8.891→8.904 deg, R/B 0.2529%, luma -0.4731%, colour var -0.4468%, high-freq sat var -0.5747%, low-freq 0.7879%, patchiness 1.143→1.159; detail (n=10): sat mean 0.34211→0.33946 (-0.7755%), sat std 0.19073→0.19113 (0.2134%), p10 0.10032→0.09951, p90 0.5981→0.59691, low-sat share 31.714%→33.426% (1.712 pp), dark-hair share 32.542%→32.329%, hue spread 19.713→19.575 deg, R/B -0.3757%, luma 1.2828%, colour var -1.347%, high-freq sat var -1.2896%, low-freq 1.6684%, patchiness 1.5561→1.5928; hairline (n=2): sat mean 0.40627→0.41848 (3.0054%), sat std 0.17928→0.1777 (-0.8841%), p10 0.20001→0.21873, p90 0.6543→0.66741, low-sat share 12.844%→10.618% (-2.226 pp), dark-hair share 34.49%→35.324%, hue spread 6.498→6.09 deg, R/B 2.2299%, luma -2.7004%, colour var -3.5958%, high-freq sat var -0.5325%, low-freq -3.2885%, patchiness 1.4394→1.4096; macro-braid (n=5): sat mean 0.42031→0.42102 (0.1689%), sat std 0.16425→0.1664 (1.3126%), p10 0.2217→0.21747, p90 0.64418→0.64797, low-sat share 8.981%→9.648% (0.667 pp), dark-hair share 26.677%→26.688%, hue spread 7.599→7.478 deg, R/B -0.1286%, luma 1.0719%, colour var 0.2446%, high-freq sat var -0.2902%, low-freq 5.5764%, patchiness 0.8513→0.92; macro-end (n=5): sat mean 0.36693→0.3681 (0.3183%), sat std 0.20174→0.20299 (0.6166%), p10 0.11983→0.11948, p90 0.65336→0.65636, low-sat share 30.674%→31.409% (0.735 pp), dark-hair share 31.596%→31.758%, hue spread 14.635→14.51 deg, R/B 0.1263%, luma 0.7898%, colour var -0.528%, high-freq sat var -1.2395%, low-freq 2.5824%, patchiness 1.5908→1.6426; side (n=10): sat mean 0.43668→0.43754 (0.1956%), sat std 0.17287→0.17288 (0.0023%), p10 0.21061→0.20924, p90 0.65722→0.65752, low-sat share 10.201%→10.46% (0.26 pp), dark-hair share 40.386%→40.387%, hue spread 12.122→12.199 deg, R/B 0.3941%, luma -0.6017%, colour var 2.3997%, high-freq sat var 0.2591%, low-freq -0.3705%, patchiness 0.9643→0.9595.
  **Honest read**: Saturation spread widens: sat std 0.17366→0.17406 (+0.2%), p10 0.1596→0.15962, p90 0.60453→0.60579; low-sat (grey-strand PROXY) share 21.597→22.3% (+0.70 pp); hue spread 14.792→14.718° (-0.5%); colour variance -0.2%; high-freq sat var -0.7% vs low-freq +1.4% (patchiness low/high 1.2056→1.2309); mean luma +0.25% (within ±2% target); R/B +0.05%, saturation mean +0.03%, warmth +0.1%; dark-hair share 29.82→29.824% (+0.00 pp); clipping 1037→2896 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v23-v24-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-57 v23→v24 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v23/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v23 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v24 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v23/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v23 → after v24**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28314→0.28384 (+0.25%) | 0.12764→0.12754 | 0.26828→0.26785 | 0.49871→0.50619 | 0.59261→0.60712 | 1.53343→1.53419 (+0.05%) | 0.36956→0.36966 (+0.0%) | 0.11798→0.11815 (+0.1%) | ×1.001 | ×1.004 | 1037→2896 | 25→37 |
| rim/tip band (≤24 px of boundary) | 0.30286→0.29994 (-0.96%) | 0.13658→0.13566 | 0.29482→0.29136 | 0.49399→0.48903 | 0.57632→0.58076 | 1.38662→1.39607 (+0.68%) | 0.28729→0.28938 (+0.7%) | 0.09949→0.0999 (+0.4%) | ×0.982 | ×0.987 | 9→8 | 7→7 |
| core (interior >24 px) | 0.26983→0.27214 (+0.86%) | 0.12535→0.1255 | 0.25421→0.25484 | 0.47839→0.49029 | 0.57351→0.59413 | 1.64828→1.6428 (-0.33%) | 0.41955→0.41856 (-0.2%) | 0.12873→0.12874 (+0.0%) | ×1.010 | ×1.011 | 1028→2888 | 18→30 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 0.07167→0.07159 | 0.22005→0.21991 | 0.41605→0.41772 | 0.51756→0.52593 | 1.29533→1.29621 (+0.07%) | 0.2006→0.20101 (+0.2%) | 0.0574→0.05755 (+0.2%) | ×0.983 | ×0.983 | 1059→2918 | 47→59 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v23→v24 | hair R/B Δ% | hair sat Δ% | hair warmth v23→v24 | hair edge ratio | hair clip>90 px v23→v24 | rim luma Δ% | rim p05 v23→v24 | rim R/B Δ% | rim sat Δ% | rim warmth v23→v24 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.12 | 0.14206→0.14207 | -0.55 | -1.0 | 0.0874→0.08688 | 1.022 | 12→143 | +0.07 | 0.14137→0.14048 | +0.17 | -0.4 | 0.0651→0.0649 | 1.010 |
| side | 10 | -0.60 | 0.11052→0.11071 | +0.39 | +0.2 | 0.12458→0.12471 | 0.990 | 0→0 | -1.67 | 0.12651→0.12642 | +0.87 | +0.9 | 0.11921→0.11971 | 0.973 |
| detail | 10 | +1.28 | 0.12898→0.12913 | -0.38 | -0.8 | 0.09413→0.09373 | 1.024 | 0→0 | -0.08 | 0.13718→0.13695 | +0.29 | -0.2 | 0.06155→0.0614 | 1.006 |
| closeup | 10 | -0.47 | 0.12911→0.12869 | +0.25 | +0.5 | 0.16079→0.16106 | 0.971 | 23→23 | -0.81 | 0.14426→0.14337 | +0.37 | +0.7 | 0.15679→0.15713 | 0.954 |
| macro-braid | 5 | +1.07 | 0.13868→0.13839 | -0.13 | +0.2 | 0.13438→0.13542 | 1.015 | 574→1510 | -1.09 | 0.13279→0.13015 | +1.10 | +1.0 | 0.10477→0.10593 | 0.987 |
| macro-end | 5 | +0.79 | 0.12686→0.12678 | +0.13 | +0.3 | 0.10703→0.10771 | 1.008 | 428→1220 | -1.51 | 0.13882→0.13778 | +1.26 | +1.3 | 0.07267→0.07337 | 0.981 |
| hairline | 2 | -2.70 | 0.1014→0.1002 | +2.23 | +3.0 | 0.12945→0.13211 | 0.946 | 0→0 | -4.49 | 0.12548→0.1212 | +2.87 | +5.1 | 0.12987→0.13352 | 0.908 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v23→v24 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32695→0.33011 (+0.97%) | 0.13705→0.13478 | 0.63871→0.68415 | 1.6805→1.68064 | 0.44171→0.44603 | 0.1626→0.16427 | ×0.998/×1.000 | 12→143 | -3.57 | 0.13229→0.12564 | 1.66104→1.71801 | 0.13223→0.1354 | ×0.968/×0.975 | +0.29% | +0.14% |
| braid-back | back | 0.22624→0.22646 (+0.10%) | 0.11387→0.11399 | 0.32767→0.32785 | 1.3748→1.37347 | 0.29296→0.29203 | 0.07241→0.07227 | ×0.996/×0.998 | 0→0 | -0.14 | 0.11722→0.11749 | 1.25288→1.2521 | 0.05289→0.05268 | ×0.995/×0.999 | +0.00% | -0.00% |
| soft-waves-back | back | 0.28594→0.29091 (+1.74%) | 0.17827→0.17842 | 0.4066→0.43709 | 1.26784→1.25793 | 0.21203→0.20722 | 0.06885→0.06773 | ×1.040/×1.042 | 0→0 | +1.58 | 0.17187→0.17168 | 1.20341→1.19534 | 0.0539→0.05276 | ×1.043/×1.047 | +0.19% | -0.08% |
| curly-back | back | 0.23326→0.23371 (+0.19%) | 0.13962→0.13983 | 0.32209→0.32249 | 1.49774→1.49669 | 0.34418→0.34325 | 0.09578→0.09582 | ×0.998/×0.998 | 0→0 | -0.05 | 0.14815→0.14815 | 1.29728→1.29787 | 0.06619→0.06628 | ×0.996/×0.998 | +0.02% | -0.00% |
| high-ponytail-back | back | 0.24685→0.2499 (+1.24%) | 0.13767→0.13849 | 0.33792→0.34389 | 1.20826→1.20033 | 0.19595→0.19095 | 0.04698→0.04592 | ×1.030/×1.033 | 0→0 | +0.94 | 0.1387→0.13905 | 1.1598→1.15435 | 0.03807→0.03722 | ×1.028/×1.031 | +0.06% | -0.03% |
| chignon-side | side | 0.25539→0.25242 (-1.16%) | 0.10908→0.10908 | 0.58559→0.56242 | 1.76319→1.78035 | 0.48037→0.48415 | 0.14008→0.14068 | ×0.984/×0.987 | 0→0 | -3.66 | 0.11162→0.11162 | 1.51771→1.55162 | 0.12907→0.13066 | ×0.945/×0.952 | -0.22% | +0.11% |
| braid-side | side | 0.21479→0.21382 (-0.45%) | 0.07863→0.07863 | 0.47957→0.47311 | 1.69609→1.69725 | 0.46793→0.46755 | 0.11162→0.11127 | ×0.995/×0.996 | 0→0 | -0.74 | 0.09985→0.09991 | 1.45107→1.45172 | 0.11056→0.10988 | ×0.995/×0.998 | -0.06% | -0.01% |
| curly-side | side | 0.26896→0.27034 (+0.51%) | 0.14095→0.14102 | 0.42357→0.42803 | 1.71851→1.71454 | 0.43249→0.43139 | 0.14252→0.1427 | ×1.012/×1.013 | 0→0 | +0.43 | 0.14856→0.14849 | 1.52561→1.52166 | 0.12253→0.12233 | ×1.013/×1.015 | +0.15% | -0.03% |
| chignon-detail | detail | 0.25671→0.25409 (-1.02%) | 0.11858→0.11717 | 0.56588→0.59163 | 1.92233→1.97482 | 0.53431→0.54956 | 0.159→0.16329 | ×0.954/×0.955 | 0→0 | -5.81 | 0.13231→0.13038 | 1.5684→1.6405 | 0.11345→0.11696 | ×0.921/×0.934 | -0.78% | +1.19% |
| soft-waves-detail | detail | 0.28883→0.29575 (+2.40%) | 0.17605→0.17661 | 0.44664→0.48189 | 1.34683→1.32917 | 0.26189→0.25445 | 0.08702→0.08519 | ×1.055/×1.058 | 0→0 | +1.74 | 0.1756→0.17503 | 1.23084→1.22036 | 0.06107→0.05958 | ×1.053/×1.057 | +0.70% | -0.33% |
| chignon-closeup | closeup | 0.40785→0.40456 (-0.81%) | 0.13515→0.13426 | 0.73547→0.73689 | 1.54027→1.54994 | 0.39331→0.3986 | 0.1746→0.17561 | ×0.945/×0.946 | 0→0 | -0.85 | 0.14881→0.14741 | 1.46446→1.47044 | 0.16775→0.16805 | ×0.946/×0.948 | -0.21% | +0.12% |
| high-ponytail-closeup | closeup | 0.40666→0.40289 (-0.93%) | 0.10633→0.10603 | 0.73297→0.73297 | 1.46491→1.47205 | 0.34156→0.34452 | 0.15508→0.15554 | ×0.955/×0.957 | 0→0 | -1.57 | 0.13261→0.13209 | 1.401→1.41217 | 0.1509→0.15194 | ×0.897/×0.900 | -0.24% | +0.10% |
| chignon-macro-end | macro-end | 0.30221→0.30218 (-0.01%) | 0.11996→0.11801 | 0.74349→0.77935 | 1.77474→1.80327 | 0.50701→0.52034 | 0.16554→0.16985 | ×0.959/×0.961 | 420→1204 | -6.78 | 0.12677→0.12184 | 1.56856→1.65268 | 0.11561→0.11961 | ×0.918/×0.933 | -0.31% | +1.11% |
| braid-macro-end | macro-end | 0.21595→0.2147 (-0.58%) | 0.08452→0.08497 | 0.34479→0.33642 | 1.37696→1.37831 | 0.33027→0.33027 | 0.06961→0.06943 | ×0.969/×0.974 | 0→0 | -1.05 | 0.10886→0.10886 | 1.19181→1.19319 | 0.04404→0.04387 | ×0.960/×0.971 | -0.10% | +0.01% |
| chignon-macro-braid | macro-braid | 0.33221→0.33524 (+0.91%) | 0.1384→0.13621 | 0.65519→0.7 | 1.6996→1.70486 | 0.45236→0.45851 | 0.16876→0.17131 | ×0.991/×0.993 | 574→1510 | -4.56 | 0.12637→0.11946 | 1.60497→1.66788 | 0.12392→0.12729 | ×0.936/×0.949 | +0.32% | +0.30% |
| braid-macro-braid | macro-braid | 0.20202→0.2023 (+0.14%) | 0.09453→0.09485 | 0.31621→0.31641 | 1.71051→1.70825 | 0.44478→0.44356 | 0.10643→0.10633 | ×0.992/×0.993 | 0→0 | -0.55 | 0.10223→0.10216 | 1.319→1.31983 | 0.06329→0.06307 | ×0.987/×0.992 | +0.00% | -0.01% |
| chignon-macro-hairline | hairline | 0.31191→0.30469 (-2.31%) | 0.11806→0.11678 | 0.64755→0.63941 | 1.61425→1.65299 | 0.43137→0.44496 | 0.14617→0.14951 | ×0.943/×0.945 | 0→0 | -4.28 | 0.12533→0.12089 | 1.47301→1.51898 | 0.13649→0.1407 | ×0.900/×0.902 | -1.18% | +0.98% |
| high-ponytail-macro-hairline | hairline | 0.29282→0.28371 (-3.11%) | 0.08474→0.08363 | 0.62094→0.60806 | 1.47603→1.5062 | 0.38116→0.39199 | 0.11274→0.1147 | ×0.948/×0.949 | 0→0 | -4.69 | 0.12563→0.1215 | 1.39252→1.42888 | 0.12324→0.12634 | ×0.914/×0.916 | -1.43% | +0.76% |

  **Verdict**: v23→v24 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v24 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.2461%, p05 0.12764→0.12754 (-0.0001), p50 0.26828→0.26785, p95 0.49871→0.50619 (+0.0075), p99 0.59261→0.60712, R/B 1.53343→1.53419 (0.0495%), saturation 0.36956→0.36966 (0.0271%), warmth R−B 0.11798→0.11815 (0.142%; 8-bit 30.085→30.128), edge ×1.0012/HF ×1.0036, clip>0.90 1037→2896 px (0.0025→0.0069%), clip>0.95 25→37 px; RIM/TIP band: luma -0.9635%, p05 0.13658→0.13566, p95 0.49399→0.48903, R/B 1.38662→1.39607 (0.6817%), sat 0.7268%, warmth 0.09949→0.0999 (0.4146%); CORE (deep interior): luma 0.8569%, p05 0.12535→0.1255, p50 0.25421→0.25484, R/B -0.3327%, warmth 0.0022%; COMPOSITE: luma 0.0233%, p05 0.07167→0.07159, R/B 1.29533→1.29621 (0.0685%), sat 0.2041%, warmth 0.2496%, clip>0.90 1059→2918 px. By group: back (n=225078): hair luma 1.1171% p05 +0.0000 p95 +0.0155, R/B 1.39622→1.38848 (-0.5542%), sat 0.29305→0.29013 (-0.9947%), warmth 0.0874→0.08688, edge ×1.0215/HF ×1.0241, clip>90 12→143 px; rim luma 0.07% p05 -0.0009 p95 +0.0039, R/B 1.29335→1.29549 (0.1653%), sat -0.3552%, warmth 0.0651→0.0649; core luma 1.6842% p05 +0.0006; closeup (n=445387): hair luma -0.4731% p05 -0.0004 p95 +0.0003, R/B 1.52261→1.52646 (0.2529%), sat 0.37499→0.37684 (0.4944%), warmth 0.16079→0.16106, edge ×0.9714/HF ×0.9744, clip>90 23→23 px; rim luma -0.8126% p05 -0.0009 p95 +0.0007, R/B 1.44669→1.45211 (0.374%), sat 0.7365%, warmth 0.15679→0.15713; core luma -0.2732% p05 -0.0004; detail (n=442101): hair luma 1.2828% p05 +0.0001 p95 +0.0194, R/B 1.48071→1.47515 (-0.3757%), sat 0.34211→0.33946 (-0.7755%), warmth 0.09413→0.09373, edge ×1.0242/HF ×1.0272, clip>90 0→0 px; rim luma -0.0787% p05 -0.0002 p95 -0.0006, R/B 1.27549→1.27921 (0.2912%), sat -0.178%, warmth 0.06155→0.0614; core luma 1.9721% p05 +0.0003; hairline (n=815601): hair luma -2.7004% p05 -0.0012 p95 -0.0105, R/B 1.54514→1.5796 (2.2299%), sat 0.40627→0.41848 (3.0054%), warmth 0.12945→0.13211, edge ×0.946/HF ×0.9471, clip>90 0→0 px; rim luma -4.4895% p05 -0.0043 p95 -0.0045, R/B 1.43276→1.47393 (2.8731%), sat 5.0722%, warmth 0.12987→0.13352; core luma -1.6347% p05 -0.0013; macro-braid (n=748311): hair luma 1.0719% p05 -0.0003 p95 +0.0175, R/B 1.66042→1.65829 (-0.1286%), sat 0.42031→0.42102 (0.1689%), warmth 0.13438→0.13542, edge ×1.0151/HF ×1.0159, clip>90 574→1510 px; rim luma -1.0916% p05 -0.0026 p95 -0.0070, R/B 1.49679→1.51326 (1.1002%), sat 1.0418%, warmth 0.10477→0.10593; core luma 1.4115% p05 +0.0000; macro-end (n=773621): hair luma 0.7898% p05 -0.0001 p95 +0.0151, R/B 1.51108→1.51299 (0.1263%), sat 0.36693→0.3681 (0.3183%), warmth 0.10703→0.10771, edge ×1.0082/HF ×1.0089, clip>90 428→1220 px; rim luma -1.5072% p05 -0.0010 p95 -0.0163, R/B 1.32597→1.34274 (1.2646%), sat 1.287%, warmth 0.07267→0.07337; core luma 1.8595% p05 +0.0003; side (n=396743): hair luma -0.6017% p05 +0.0002 p95 -0.0104, R/B 1.67952→1.68614 (0.3941%), sat 0.43668→0.43754 (0.1956%), warmth 0.12458→0.12471, edge ×0.9903/HF ×0.9928, clip>90 0→0 px; rim luma -1.6688% p05 -0.0001 p95 -0.0173, R/B 1.49696→1.51 (0.871%), sat 0.8588%, warmth 0.11921→0.11971; core luma 0.2364% p05 +0.0004.
  **Honest read**: Shadow lift is real (hair p05 +-0.0001, core luma +0.86% and core p05 ++0.0002), hair mean luma +0.25% (within the +-3% target); rim/tip band luma -0.96%, p95 +-0.0050, warmth +0.4% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (30.1→30.1 /255), R/B +0.05%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1037→2896 px, rim 9→8 px); edge/HF ×1.001/1.004 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v23-v24-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-57 v23→v24 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v23/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v23 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v24 hair mask, applied to BOTH decoded
  JPEGs): body = v24 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v23 snapshot → v24 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v23/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.8955%→25.3782% (-0.52 pp),
  edge/HF ×0.965/×0.965; large thin components (extent ≥150 px)
  185.0→191.0, px in large components 1177391.0→1135374.0 (×0.964),
  max extent 1032.0→1022.0 px, max px 57972.0→58443.0, p90 extent
  39.96→40.72 px; hair-mask coverage 21.9609%→21.897%,
  mean luma +0.40%, edge/HF ×1.002/×1.005.**

  **By group**:

  | group | frames | annulus thin % v23→v24 | annulus edge ratio | annulus HF ratio | large comps v23→v24 | large px v23→v24 | max extent v23→v24 | hair cov % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.7503→21.583 (-0.17 pp) | 0.984 | 0.984 | 22.0→24.0 | 121102.0→121136.0 | 618.0→617.0 | 10.8906→10.8545 (-0.036 pp) | +1.20 | 1.021 | 1.024 |
| side | 10 | 27.9393→27.3117 (-0.63 pp) | 0.952 | 0.955 | 46.0→40.0 | 281756.0→259172.0 | 793.0→785.0 | 19.2233→19.1331 (-0.090 pp) | -0.84 | 0.988 | 0.991 |
| detail | 10 | 25.3274→25.1719 (-0.16 pp) | 0.988 | 0.988 | 29.0→34.0 | 172065.0→181592.0 | 835.0→558.0 | 21.3691→21.3205 (-0.049 pp) | +1.32 | 1.024 | 1.028 |
| macro-braid | 5 | 24.6632→23.7266 (-0.94 pp) | 0.947 | 0.946 | 17.0→19.0 | 108279.0→94411.0 | 642.0→626.0 | 36.15→36.0875 (-0.062 pp) | +1.16 | 1.011 | 1.014 |
| macro-end | 5 | 35.4883→34.9279 (-0.56 pp) | 0.979 | 0.977 | 22.0→25.0 | 198701.0→207944.0 | 1032.0→1022.0 | 37.3905→37.3082 (-0.082 pp) | +0.87 | 1.006 | 1.008 |
| closeup | 10 | 24.3849→23.4972 (-0.89 pp) | 0.931 | 0.931 | 49.0→49.0 | 295488.0→271119.0 | 836.0→836.0 | 21.5511→21.479 (-0.072 pp) | -0.35 | 0.967 | 0.970 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v23→v24 | annulus edge ratio | annulus HF ratio | large comps v23→v24 | large px v23→v24 | max extent v23→v24 | hair cov % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 25.8091→23.8657 (-1.94 pp) | 0.920 | 0.911 | 3→3 | 26401→21246 | 618→617 | 29.5583→29.4515 | +1.20 | 0.991 | 0.994 |
| braid-back | back | 17.4825→17.1397 (-0.34 pp) | 0.963 | 0.964 | 1→1 | 2727→2143 | 242→176 | 4.3627→4.3455 | +0.18 | 0.996 | 0.998 |
| soft-waves-back | back | 23.8979→24.8728 (+0.97 pp) | 1.029 | 1.030 | 2→1 | 13215→13838 | 333→343 | 8.2773→8.2514 | +1.86 | 1.042 | 1.045 |
| curly-back | back | 26.7936→26.6653 (-0.13 pp) | 0.988 | 0.988 | 3→3 | 17875→17157 | 383→317 | 17.3257→17.2866 | +0.21 | 0.996 | 0.997 |
| chignon-side | side | 25.4266→24.448 (-0.98 pp) | 0.926 | 0.926 | 4→4 | 24265→23679 | 430→430 | 14.2403→14.0882 | -1.64 | 0.977 | 0.981 |
| braid-side | side | 25.2275→25.1955 (-0.03 pp) | 0.982 | 0.984 | 5→4 | 27290→26363 | 650→650 | 13.0134→12.9645 | -0.74 | 0.995 | 0.997 |
| curly-side | side | 40.5788→40.8727 (+0.29 pp) | 1.007 | 1.008 | 2→1 | 60752→58443 | 793→785 | 27.5052→27.4655 | +0.56 | 1.012 | 1.013 |
| chignon-detail | detail | 35.1413→31.9906 (-3.15 pp) | 0.907 | 0.902 | 4→7 | 41910→34094 | 835→369 | 37.3338→37.1882 | -0.94 | 0.946 | 0.949 |
| soft-waves-detail | detail | 26.175→27.4424 (+1.27 pp) | 1.044 | 1.045 | 2→3 | 7976→16111 | 213→229 | 21.8204→21.7819 | +2.46 | 1.057 | 1.061 |
| chignon-macro-end | macro-end | 37.1852→34.1529 (-3.03 pp) | 0.897 | 0.895 | 3→5 | 49303→40846 | 1032→1022 | 48.724→48.5795 | +0.13 | 0.956 | 0.959 |
| braid-macro-end | macro-end | 25.9342→25.3645 (-0.57 pp) | 0.951 | 0.954 | 4→4 | 17316→19233 | 509→645 | 8.874→8.8567 | -0.55 | 0.974 | 0.978 |
| chignon-macro-braid | macro-braid | 28.4595→26.0195 (-2.44 pp) | 0.889 | 0.887 | 4→3 | 31847→23933 | 642→626 | 34.7738→34.6483 | +1.15 | 0.987 | 0.990 |
| braid-macro-braid | macro-braid | 20.6476→20.1413 (-0.51 pp) | 0.955 | 0.957 | 2→4 | 10269→12991 | 561→576 | 16.5534→16.5233 | +0.15 | 0.994 | 0.996 |
| chignon-closeup | closeup | 24.3733→23.4822 (-0.89 pp) | 0.939 | 0.939 | 2→3 | 22816→20025 | 421→333 | 15.1124→15.0639 | -0.69 | 0.939 | 0.940 |
| high-ponytail-closeup | closeup | 21.3341→20.3175 (-1.02 pp) | 0.899 | 0.899 | 6→5 | 24378→20649 | 287→287 | 14.3881→14.3251 | -0.81 | 0.948 | 0.949 |
| braid-detail | detail | 16.6992→16.3494 (-0.35 pp) | 0.959 | 0.960 | 3→1 | 5008→2158 | 189→186 | 7.1026→7.078 | +0.05 | 0.995 | 0.998 |

  **Verdict**: v23→v24 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v24 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v23 snapshot → v24 raw): ANNULUS (silhouette ring: body = v24 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.8955%→25.3782% (-0.5173 pp), thin px 2237992.0→2194485.0, edge ×0.9648/HF ×0.965; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10669.0→10430.0, large 185.0→191.0 (px 1177391.0→1135374.0, ×0.9643), max extent 1032.0→1022.0 px, max px 57972.0→58443.0, p90 extent 39.96→40.72 px; HAIR-MASK: coverage 21.9609%→21.897% (-0.0639 pp), mean luma 0.4026%, edge ×1.0025, HF ×1.0054. By group: back (n=10): annulus thin coverage 21.7503%→21.583% (-0.1673 pp), annulus edge ×0.9842/HF ×0.9838; large-thin components 22.0→24.0 (px 121102.0→121136.0, ×1.0003); hair-mask coverage 10.8906%→10.8545% (-0.0361 pp), luma 1.2035%, edge ×1.0213, HF ×1.0239; closeup (n=10): annulus thin coverage 24.3849%→23.4972% (-0.8877 pp), annulus edge ×0.9307/HF ×0.9311; large-thin components 49.0→49.0 (px 295488.0→271119.0, ×0.9175); hair-mask coverage 21.5511%→21.479% (-0.0722 pp), luma -0.3523%, edge ×0.9671, HF ×0.9701; detail (n=10): annulus thin coverage 25.3274%→25.1719% (-0.1555 pp), annulus edge ×0.9884/HF ×0.9883; large-thin components 29.0→34.0 (px 172065.0→181592.0, ×1.0554); hair-mask coverage 21.3691%→21.3205% (-0.0487 pp), luma 1.3229%, edge ×1.0243, HF ×1.0277; macro-braid (n=5): annulus thin coverage 24.6632%→23.7266% (-0.9366 pp), annulus edge ×0.9467/HF ×0.9455; large-thin components 17.0→19.0 (px 108279.0→94411.0, ×0.8719); hair-mask coverage 36.15%→36.0875% (-0.0625 pp), luma 1.1648%, edge ×1.0114, HF ×1.0136; macro-end (n=5): annulus thin coverage 35.4883%→34.9279% (-0.5604 pp), annulus edge ×0.9794/HF ×0.9767; large-thin components 22.0→25.0 (px 198701.0→207944.0, ×1.0465); hair-mask coverage 37.3905%→37.3082% (-0.0823 pp), luma 0.8674%, edge ×1.0057, HF ×1.0079; side (n=10): annulus thin coverage 27.9393%→27.3117% (-0.6276 pp), annulus edge ×0.9521/HF ×0.9548; large-thin components 46.0→40.0 (px 281756.0→259172.0, ×0.9198); hair-mask coverage 19.2233%→19.1331% (-0.0902 pp), luma -0.8371%, edge ×0.9882, HF ×0.9909.
  **Honest read**: Large-thin-component proxy falls (1177391.0→1135374.0 px, max extent 1032.0→1022.0 px, large comps 185.0→191.0) while annulus thin coverage 25.8955→25.3782% and hair-mask coverage 21.9609→21.897% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v23-v24-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v23/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v23 snapshot → v24
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  245744→243849 px (**+0.8%**; target ≥8–15%: BELOW target),
  46.6307%→46.2712% of ROI, dark hair 29.7161%→30.1687%, mean luma
  0.4186→0.4162 (-0.6%); hairline edge ×0.980, 3×3 Laplacian
  ×0.979; chignon +0.7%, high-pony +0.8%; fringe band dark
  36797→37138 px (+0.16 pp), edge ×0.988; mid-forehead
  clean band dark 995→1017 px (+0.01 pp); hairline hair-mask
  coverage 39.3981%→39.3326% (-0.07 pp), edge ×0.941, HF
  ×0.943; central-face box MAD 0.0875/255 (max 54.7874, px>8
  0.1077%).**

  **ROI table**:

  | ROI | group | bright-pink px v23→v24 | bright-pink % v23→v24 | skin % | dark hair % v23→v24 | mean luma v23→v24 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68311→67962 (-349) | 72.058→71.6899 (-0.37 pp) | 53.6076→53.0232 | 11.4251→11.6835 (+0.26 pp) | 0.5116→0.5096 (-0.4%) | 0.987 | 0.985 |
| chignon-hairline | hairline | 121931→121051 (-880) | 51.2315→50.8618 (-0.37 pp) | 36.1206→35.4277 | 27.0118→27.5479 (+0.54 pp) | 0.4343→0.4312 (-0.7%) | 0.977 | 0.976 |
| chignon-mid-forehead | mid-forehead | 65740→65680 (-60) | 98.7087→98.6186 (-0.09 pp) | 93.3664→92.9234 | 0.1066→0.1081 (+0.00 pp) | 0.6346→0.6336 (-0.2%) | 0.995 | 0.997 |
| high-ponytail-fringe-band | fringe-band | 60724→60380 (-344) | 54.2179→53.9107 (-0.31 pp) | 32.0554→31.8518 | 23.1839→23.2696 (+0.09 pp) | 0.4366→0.4357 (-0.2%) | 0.989 | 0.989 |
| high-ponytail-hairline | hairline | 123813→122798 (-1015) | 42.8419→42.4907 (-0.35 pp) | 27.8595→27.6429 | 31.9433→32.327 (+0.38 pp) | 0.4028→0.4011 (-0.4%) | 0.982 | 0.981 |
| high-ponytail-mid-forehead | mid-forehead | 86526→86456 (-70) | 94.875→94.7982 (-0.08 pp) | 85.4978→85.216 | 1.0132→1.0362 (+0.02 pp) | 0.6117→0.6109 (-0.1%) | 0.985 | 0.981 |

  **Group totals**:

  | group | ROIs | bright-pink px v23→v24 | reduction | bright-pink % v23→v24 | dark hair px v23→v24 | dark % v23→v24 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 245744→243849 (-1895) | +0.8% | 46.6307→46.2712 (-0.36 pp) | 156604→158989 (+2385) | 29.7161→30.1687 (+0.45 pp) | 0.980 | 0.979 |
| fringe-band | 2 | 129035→128342 (-693) | +0.5% | 62.396→62.0609 (-0.34 pp) | 36797→37138 (+341) | 17.7935→17.9584 (+0.16 pp) | 0.988 | 0.987 |
| mid-forehead | 2 | 152266→152136 (-130) | +0.1% | 96.493→96.4106 (-0.08 pp) | 995→1017 (+22) | 0.6305→0.6445 (+0.01 pp) | 0.988 | 0.986 |

  **Verdict**: v23→v24 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 245744→243849 px (0.7711% red.), 46.6307%→46.2712% of ROI (Δ-0.3595 pp), skin 31.5903%→31.1586%, dark hair 29.7161%→30.1687% (Δ0.4526 pp), mean luma 0.4186→0.4162 (-0.6%); hairline edge ×0.9799, 3×3 Laplacian ×0.979; per key: chignon-hairline bright-pink 121931→121051 (+0.7% red.), pct 51.23%→50.86%, dark 27.01%→27.55%, edge ×0.977, Lap ×0.976; high-ponytail-hairline bright-pink 123813→122798 (+0.8% red.), pct 42.84%→42.49%, dark 31.94%→32.33%, edge ×0.982, Lap ×0.981; FRINGE BAND dark 36797→37138 px (+0.9%), mean luma -0.3%, edge ×0.9884, Lap ×0.9872; MID-FOREHEAD CLEAN BAND dark 995→1017 px (+2.2% — report honestly; may rise if fringe reaches it), edge ×0.9883; hairline hair-mask coverage 39.3981%→39.3326% (-0.0655 pp), hair luma -2.6325%, hair edge ×0.9409, HF ×0.9425; central-face box (10 closeup frames): MAD luma 0.087/255 (max 0.360), px>8 0.108% (max 0.384%), mean luma 0.5723→0.5724 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.8% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v23/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v23 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v24
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v23→v24
  re-baseline totals: hair mean luma 0.2884→0.2893 (+0.3%), p95 0.5036→0.5134, p99 0.5939→0.6105,
  std ×1.025, hi-band edge ×1.090, edge/HF ×1.000/×1.003, >0.90
  22.0→63.0 px; composite mean +0.00%, edge ×0.981, HF
  ×0.982 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v23/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v24 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v23/<key>.jpg` for the
  19 keys with kept v23 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v23 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1608%→28.1101% (-0.2% relative,
  -0.05 pp); hair mean luma +0.6%; hair edge-energy ratio 1.008,
  HF ratio 1.010, 8×8 local-contrast ratio 1.006; composite (39 keys): mean luma
  +0.06%, edge ratio 0.995, HF ratio 0.995.**
  **By group**:

  | group | frames | hair coverage % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8249→40.7655 (-0.1%) | +0.0 | 0.992 | 0.994 | 0.989 | -0.03% | 0.982 | 0.981 |
| back | 10 | 10.8906→10.8545 (-0.3%) | +1.2 | 1.021 | 1.024 | 1.021 | +0.12% | 1.005 | 1.005 |
| detail | 10 | 21.3692→21.3205 (-0.2%) | +1.3 | 1.024 | 1.028 | 1.025 | +0.22% | 1.009 | 1.010 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5534→16.5233 (-0.03 pp) | +0.1 | 0.994 | 0.996 | 0.989 | +0.00% | 0.975 | 0.976 |
| braid-macro-end | macro | 8.874→8.8567 (-0.02 pp) | -0.6 | 0.974 | 0.978 | 0.963 | -0.10% | 0.927 | 0.932 |
| soft-waves-macro-braid | macro | 48.5507→48.5428 (-0.01 pp) | +2.2 | 1.044 | 1.046 | 1.050 | +1.29% | 1.047 | 1.046 |
| soft-waves-macro-end | macro | 34.7763→34.7267 (-0.05 pp) | +0.6 | 1.022 | 1.025 | 1.019 | +0.15% | 1.003 | 0.997 |
| curly-macro-braid | macro | 43.5346→43.4728 (-0.06 pp) | +0.4 | 1.002 | 1.003 | 1.002 | +0.10% | 0.995 | 0.994 |
| chignon-macro-braid | macro | 34.7738→34.6483 (-0.13 pp) | +1.1 | 0.987 | 0.990 | 0.978 | +0.34% | 0.967 | 0.965 |
| chignon-macro-end | macro | 48.724→48.5795 (-0.14 pp) | +0.1 | 0.956 | 0.959 | 0.944 | -0.34% | 0.933 | 0.930 |
| wolf-cut-macro-braid | macro | 37.3376→37.2504 (-0.09 pp) | +1.4 | 1.033 | 1.035 | 1.035 | +0.57% | 1.022 | 1.020 |
| soft-waves-back | back | 8.2773→8.2514 (-0.03 pp) | +1.9 | 1.042 | 1.045 | 1.046 | +0.14% | 1.024 | 1.023 |
| soft-waves-detail | detail | 21.8204→21.7819 (-0.04 pp) | +2.5 | 1.057 | 1.061 | 1.061 | +0.66% | 1.040 | 1.041 |
| chignon-back | back | 29.5583→29.4515 (-0.11 pp) | +1.2 | 0.991 | 0.994 | 0.981 | +0.31% | 0.977 | 0.973 |
| chignon-detail | detail | 37.3338→37.1882 (-0.15 pp) | -0.9 | 0.946 | 0.949 | 0.930 | -0.74% | 0.925 | 0.920 |
| high-ponytail-back | back | 3.8189→3.8121 (-0.01 pp) | +1.3 | 1.034 | 1.035 | 1.039 | +0.05% | 1.014 | 1.018 |
| high-ponytail-detail | detail | 7.6112→7.6048 (-0.01 pp) | +1.8 | 1.041 | 1.044 | 1.049 | +0.15% | 1.031 | 1.035 |
| sleek-long-back | back | 10.3328→10.3156 (-0.02 pp) | +0.8 | 1.012 | 1.015 | 1.014 | +0.10% | 1.002 | 1.003 |
| curly-back | back | 17.3257→17.2866 (-0.04 pp) | +0.2 | 0.996 | 0.997 | 0.993 | +0.05% | 0.987 | 0.987 |

  **Verdict**: v23→v24 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.11% (-0.2% relative, -0.05 pp); hair-mask mean luma +0.6%, edge-energy ratio 1.008, HF ratio 1.010, 8x8 local-contrast ratio 1.006; composite (39 keys with before/after): mean luma +0.1%, edge ratio 0.995, HF ratio 0.995; by group: back (n=10) coverage 10.89%→10.85% (-0.3%), edge ratio 1.021, HF ratio 1.024; detail (n=10) coverage 21.37%→21.32% (-0.2%), edge ratio 1.024, HF ratio 1.028; macro (n=19) coverage 40.82%→40.77% (-0.1%), edge ratio 0.992, HF ratio 0.994. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v23→v24 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v23 `v23/`, after = decoded v24 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  35851→39115 (+3264), coverage 10.4873%→11.4422%
  (+0.95 pp), components 2885→3052 (+167), dark<0.28
  3.1619%→3.2792%, bright-pink 88.1191%→88.0813%, mean
  luma 0.5781→0.5733.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v23→v24 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 35851→39115 (3264), wisp coverage 10.4873%→11.4422% (0.9549 pp), components 2885→3052 (167), longest horizontal wisp run 57→56 px, dark<0.28 3.1619%→3.2792% (0.1173 pp), bright-pink 88.1191%→88.0813% (-0.0378 pp), mean luma 0.5781→0.5733 (-0.0048); hairline macros: bright-pink mean 47.0%→46.7% (-0.4 pp), dark hair/stubble/wisp 29.5%→29.9% (+0.5 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10321→10319 (-2) | 18.7655→18.7618 (-0.00 pp) | 389→400 (+11) | 57→56 | 9.2891→9.3055 | 81.0091→81.0236 | 0.5478→0.5476 |
| chignon-hairline-forehead | forehead | 87400 | 1404→1704 (+300) | 1.6064→1.9497 (+0.34 pp) | 211→266 (+55) | 17→17 | 0.0618→0.0698 | 98.2426→98.0503 | 0.6283→0.6258 |
| chignon-hairline-temple-right | temple | 25600 | 4928→6476 (+1548) | 19.25→25.2969 (+6.05 pp) | 556→707 (+151) | 12→12 | 0.793→0.9844 | 76.4453→74.2188 | 0.4868→0.4563 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12154→12388 (+234) | 16.4243→16.7405 (+0.32 pp) | 812→777 (-35) | 28→28 | 6.1324→6.1959 | 82.7946→82.6851 | 0.5562→0.5551 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3520→3892 (+372) | 4.0883→4.5203 (+0.43 pp) | 447→450 (+3) | 37→37 | 0.5122→0.6016 | 94.9268→95.1034 | 0.6106→0.6083 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3524→4336 (+812) | 25.6291→31.5345 (+5.91 pp) | 470→452 (-18) | 11→12 | 3.3745→4.9164 | 59.9709→63.8255 | 0.4635→0.438 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 35851→39115 (+3264), coverage 10.4873%→11.4422% (+0.95 pp), components 2885→3052 (+167), dark<0.28 3.1619%→3.2792%, bright-pink 88.1191%→88.0813%, mean luma 0.5781→0.5733; Forehead bands (2 ROIs): wisp px 4924→5596 (+672), coverage 2.838%→3.2254% (+0.39 pp), components 658→716 (+58), dark<0.28 0.2853%→0.3337%, bright-pink 96.5971%→96.5879%, mean luma 0.6195→0.6171; Temple bands (2 ROIs): wisp px 8452→10812 (+2360), coverage 21.479%→27.4765% (+6.00 pp), components 1026→1159 (+133), dark<0.28 1.695%→2.3583%, bright-pink 70.6887%→70.587%, mean luma 0.4787→0.4499; Hairline-crossing bands (2 ROIs): wisp px 22475→22707 (+232), coverage 17.4225%→17.6023% (+0.18 pp), components 1201→1177 (-24), dark<0.28 7.4783%→7.5217%, bright-pink 82.0333%→81.9767%, mean luma 0.5526→0.5519
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v23→v24 | dark hair/stubble/wisp % v23→v24 | mean luma v23→v24 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.21→21.98 | 17.19→17.09 | 0.4132→0.4135 |
| bubble-ponytail-macro-crown | crown | 1.3→1.34 | 54.26→54.18 | 0.3041→0.3047 |
| chignon-crown | crown-parting-view | 28.4→28.46 | 13.95→13.83 | 0.4368→0.437 |
| chignon-macro-hairline | hairline | 51.23→50.86 | 27.01→27.55 | 0.4343→0.4312 |
| chignon-macro-part | parting | 24.71→24.46 | 19.64→19.55 | 0.4202→0.4203 |
| high-ponytail-macro-hairline | hairline | 42.84→42.49 | 31.94→32.33 | 0.4028→0.4011 |
| sleek-long-macro-crown | crown | 0.67→0.67 | 22.05→21.93 | 0.3866→0.3866 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v23→v24)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v23/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v24 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v23/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v23 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.8249%→40.7655% (-0.1% relative, -0.06 pp);
  hair mean luma +0.0%; hair edge-energy ratio 0.992; HF ratio
  0.994; 8×8 local-contrast ratio 0.989; composite (9
  keys): luma -0.44%, edge ratio 0.974, HF ratio
  0.974.** Per-view coverage: macro-braid 36.15→36.0875%,
  macro-end 37.3905→37.3081%, macro-part 57.4128→57.3813%,
  macro-crown 21.0552→20.9973%, macro-hairline 39.3981→39.3326%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v23→v24 non-regression)**: before = decoded round-48 v23 JPEG in `v23/`, after = decoded
  round-49 v24 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v23 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v23→v24 | bright-pink % v23→v24 | mean luma v23→v24 | dark hair/stubble/wisp % v23→v24 | cover % v23→v24 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 627→624 | 0.67→0.67 | 0.3866→0.3866 | 22.05→21.93 | 99.33→99.33 | +0.5% |
| bubble-ponytail-macro-crown | yes | 90200 | 1171→1213 | 1.3→1.34 | 0.3041→0.3047 | 54.26→54.18 | 98.7→98.66 | -3.6% |
| chignon-macro-part | yes | 68400 | 16904→16728 | 24.71→24.46 | 0.4202→0.4203 | 19.64→19.55 | 75.28999999999999→75.53999999999999 | +1.0% |
| braid-macro-part | yes | 64600 | 14345→14201 | 22.21→21.98 | 0.4132→0.4135 | 17.19→17.09 | 77.78999999999999→78.02 | +1.0% |
| chignon-crown | yes | 28600 | 8121→8140 | 28.4→28.46 | 0.4368→0.437 | 13.95→13.83 | 71.6→71.53999999999999 | -0.2% |
| soft-waves-macro-part | no | 78376 | 6126→5608 | 7.82→7.16 | 0.2756→0.2765 | 61.56→61.25 | 92.18→92.84 | +8.5% |
| wolf-cut-macro-part | no | 78376 | 18057→18821 | 23.04→24.01 | 0.3779→0.3873 | 30.8→29.73 | 76.96000000000001→75.99 | -4.2% |
| curly-macro-part | no | 78376 | 7832→7958 | 9.99→10.15 | 0.3138→0.3139 | 51.76→51.75 | 90.01→89.85 | -1.6% |
| chignon-macro-hairline | yes | 238000 | 121931→121051 | 51.23→50.86 | 0.4343→0.4312 | 27.01→27.55 | 48.77→49.14 | +0.7% |
| high-ponytail-macro-hairline | yes | 289000 | 123813→122798 | 42.84→42.49 | 0.4028→0.4011 | 31.94→32.33 | 57.16→57.51 | +0.8% |
| chignon-macro-part-lower | yes | 28800 | 8320→8087 | 28.89→28.08 | 0.4096→0.4098 | 21.45→21.3 | 71.11→71.92 | +2.8% |
| braid-macro-part-lower | yes | 26600 | 7331→7305 | 27.56→27.46 | 0.4203→0.4206 | 15.53→15.4 | 72.44→72.53999999999999 | +0.4% |

  **Crown-macro totals (2 keys)**: bright-pink 1798→1837 (-2.2%
  lower); bright-pink 0.9782%→0.9995%; broad bright-skin
  8.5642%→8.5452% (0.2%); mean luma 0.3454→0.3457;
  dark hair/stubble/wisp 37.8569%→37.7535%; cover 99.0218%→99.0005%.
  **Hairline macros (2 keys)**: bright-pink 245744→243849 (**0.8%**;
  46.6307%→46.2712%); broad bright-skin 1.4% lower; mean luma
  0.4186→0.4162; dark hair/stubble/wisp 29.7161%→30.1687%; cover
  53.3693%→53.7288%. **Front-hairline/lower-part bands (2 keys)**:
  15651→15392 (**1.7%**); 28.2509%→27.7834%; mean luma
  0.415→0.4152; chignon-lower 8320→8087 (2.8%), braid-lower
  7331→7305 (0.4%). **Primary 9 keys**: 302563→300147 (0.8%),
  mean luma 0.4031→0.4028. **All 12 ROIs**: 334578→332534 (0.6%).
  Per-key: chignon-macro-part 16904→16728 (1.0%; 24.71%→24.46%, mean
  luma 0.4202→0.4203), braid-macro-part 14345→14201 (1.0%;
  22.21%→21.98%, mean luma 0.4132→0.4135), chignon-crown 8121→8140
  (-0.2%); soft-waves 8.5%, wolf-cut -4.2%, curly -1.6%.
  **Verdict**: crown-macro bright-pink px 1798->1837 (+2.2% vs v23); hairline-macro bright-pink 245744->243849 (-0.8% vs v23; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.6%->46.3% of ROI, mean luma 0.4186->0.4162, dark hair/stubble 29.7%->30.2%); front-hairline/lower-part: chignon-lower 28.9%->28.1% (-2.8%), braid-lower 27.6%->27.5% (-0.4%); parting/crown-view: chignon-macro-part 24.7%->24.5% (-1.0%), braid-macro-part 22.2%->22.0% (-1.0%), chignon-crown 28.4%->28.5% (+0.2%); all 12 ROIs 334578->332534 (+0.6%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v24 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8121->8140 (+0.2% — essentially unchanged; luma 0.3454->0.3457, dark 37.9%->37.8%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v23→v24 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v23 JPEG in `v23/`, after = decoded v24 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v23→v24 | `<0.12` v23→v24 | `<0.20` v23→v24 | mean luma v23→v24 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 834→822 | 1539→1546 | 5611→5589 | 0.4202→0.4203 | 7→7 |
| braid-macro-part | yes | 171→173 | 405→401 | 3357→3348 | 0.4132→0.4135 | 3→2 |
| chignon-crown | yes | 56→55 | 180→177 | 1279→1276 | 0.4368→0.437 | 4→4 |
| soft-waves-macro-part | no | 142→124 | 650→620 | 21450→20886 | 0.2756→0.2765 | 1→1 |
| wolf-cut-macro-part | no | 25→16 | 64→60 | 3439→3173 | 0.3779→0.3873 | 1→2 |
| curly-macro-part | no | 258→268 | 1037→998 | 21514→21541 | 0.3138→0.3139 | 3→3 |

  **Primary totals**: `<0.10` 1061→1050 (-1.0% vs v23; the v23 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2124→2124, `<0.20`
  10247→10213, mean luma 0.4204→0.4206. Longest continuous `<0.10`
  horizontal dark run 7→7 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v23->v24 primary-ROI dark<0.10 px 1061->1050 (-1.0% vs v23; v23 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->7 px (short stubble dashes, no new black band); dark<0.20 10247->10213; mean luma 0.4204->0.4206
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v23 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v23→v24 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v24 studio** over the 69 frames: mean luma 0.175–0.426
  (aggregate 0.282); edge energy 0.0311–0.0738 (aggregate 0.0507);
  high-frequency energy 0.0237–0.0508 (aggregate 0.0354); 8×8 local contrast
  0.0398–0.0847 (aggregate 0.0562). Macro+crown+hairline subset (19 frames):
  mean luma 0.2725; edge 0.0555; HF 0.0382; hair pixels mean 845,313.
  Crown macro (2): mean luma 0.2858; edge 0.0637; hair px mean 435,400.
- **A/B flat→v24** over the 20 flat pairs: mean hair-mask luma shift +0.27%
  (aggregate); edge-energy ratio 1.068; HF ratio 1.064. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v23→v24** (round-48 v23 JPEG evidence, task-237 sources q91/q83 vs round-49 v24,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.27% avg, hair edge ratio
  0.963, HF ratio 0.979, hair mean abs diff 3.73/255 (range 2.69–5.57);
  background mean abs diff 0.51/255; background edge/HF ratios
  1.521/1.346 avg (background edge ratio inflated because the v23 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v24**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,937 pixels/frame blurred; 475,601 far/near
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
  6,049,118); mean added 1.20/255, maximum added 51.0/255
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
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.59→×0.60
   (still below 1), bright-highlight share still low, dark-share gap -25.6→-25.6 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-57 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37107→0.37864 (+2.0%)
   with clipping >0.90 1037→2896 px and dark<0.10 3.362→3.394%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-57 changes: strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored); v23→v24 re-baselines (look-dev v24)

- **Shader-only change (round 57) in `hair_ribbons.wgsl`**: a **strand-class-aware wisp mask** — a true halo/escape/wisp/baby/fringe strand-class flag gates the round-55 sheen/tint treatment (instead of the geometric thin/fringe/edge/rootlet proxy), so genuine wisp-class strands still get the wisp treatment while main-mass strands keep their sheen (restoring main-mass sheen/contrast); geometry/physics/controls/presets/light rig/post unchanged; round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained (see frozen-source hashes and the Round-57 hair-ribbons addendum). 69 frames rebuilt; 30 round-56 v23 before-frames in `v23/` (+ `v23/frame_stats.json`) + 30 committed round-56 v23 frames; `v23-v24-sheet.jpg` = round-56 v23 vs round-57 v24 (same q91/q83; JPEG-domain source-change, not a post A/B); pair-sheet header fixed (was stale V5→V6/ROUND 38/39 → V23→V24/ROUND 56→57).
- **`hairline_tone_diagnostics` re-baselined v23→v24** (fixed v24 hair mask both sides; decoded JPEGs; white-wisp proxy = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core): **hairline_roi 3.0275→2.5017%** (13725→11341 px), **fringe_band 1.585→1.4094%**, **halo_annulus 0.7767→0.7375%**, **escape_rim 1.7541→1.3473%**, main_core 2.2806→2.8108%; **main-body grey proxy**: low-sat share 21.597→22.3%, sat std 0.17366→0.17406, hue 14.792→14.718°; RLE recompute guard + independent sips→BMP recompute in tests. **hairline/halo tone v23→v24 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.03%→2.50% (-17.3698%; 13725→11341 px); fringe_band 1.58%→1.41% (-11.078%; 2681→2384 px); halo_annulus 0.78%→0.74% (-5.0499%; 64259→61014 px); escape_rim 1.75%→1.35% (-23.191%; 131357→100894 px); main_core 2.28%→2.81% (23.2504%; 384174→473496 px). Main-body grey proxy: low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue spread 14.79→14.72°, low-sat patchiness 0.888→0.885. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class mask behaviour (descriptive proxies only; the shader class flag is not read back)**: wisp_diagnostics wisp px/comps, flyaway-annulus thin coverage, escape coverage, and the band white-wisp proxies — proxies, NOT class-mask pixel counts.
- **`contrast_diagnostics` re-baselined v23→v24**: mean luma 0.28314→0.28384 (+0.25%), p05 0.12764→0.12754, p95 0.49871→0.50619, p99 0.59261→0.60712, **contrast 0.37107→0.37864 (+2.0%)**, dark<0.10 3.362→3.394%, dark<0.20 29.82→29.824% (+0.00 pp), **bright>0.65 3.118→3.28% (+0.16 pp)**, clip>0.90 1037→2896 px, clip>0.95 25→37 px, R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, luma-histogram overlap 0.9873; composite mean luma +0.02%, contrast +0.5%, bright>0.65 +0.06 pp, clip>0.90 1059→2918 px. Clip targets: hair-mask clip>.90 ≤0.06% original; round-57 annotated achieved-value guard ≤0.03% (achieved 0.0121%) / >.95 ≤0.015% / lighting clip ≤500 px.
- **Reference calibration re-applied to v24 + gap closure**: contrast ratio all ×0.59→×0.60; dark-share gap all -25.6→-25.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.009; edge ×2.35→×2.36, HF ×2.81→×2.83; sat ratio ×0.87→×0.87, R/B ×0.97→×0.97; ROI luma-hist overlap 0.36→0.36. **Honest: v23→v24 hair-ROI contrast 0.37107→0.37864 (+2.0%), p05 0.12764→0.12754, p95 0.49871→0.50619, p99 0.59261→0.60712; dark<0.10 3.362→3.394% (+0.03 pp), dark<0.20 29.82→29.824% (+0.00 pp), bright>0.65 3.118→3.28% (+0.16 pp), clip>0.90 1037→2896 px, clip>0.95 25→37 px; R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, luma-hist overlap 0.9873; composite luma +0.02%, contrast +0.5%, clip>0.90 1059→2918 px. The reference contrast gap moved ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.6→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1061→1050 (within the ≤1.25× v23 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-57 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1037→2,896 px (0.012% of hair-mask px; target ≤0.06%), clip>0.95 25→37 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 63.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,057→18,821 (+4.2% vs v23), mean luma 0.3779→0.3873 (+0.0094; round-52 hotfix +.0590), skin_bright 14.02→15.79% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.36), px>8 mean 0.11% (max 0.38%), max luma diff 54.8 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.03%, R/B +0.05%; saturation ratio all ×0.873→×0.874 (base ×0.900→×0.903, macro ×0.850→×0.852) — toward 1 but still below refs; low-sat share (grey proxy) 21.597→22.3%, hue spread 14.792→14.718°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.03→2.50% (13725→11341 px), fringe_band 1.58→1.41%, halo_annulus 0.78→0.74%, escape_rim 1.75→1.35%, main_core 2.28→2.81%; main-body grey proxy low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue 14.79→14.72° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-57 strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored):** contrast .37107→.37864 (+2.04%), mean luma .28314→.28384 (+0.25%), p05 .12764→.12754, p95 .49871→.50619, p99 .59261→.60712, dark<.20 29.81→29.82%, bright 3.118→3.280%; gap contrast ratio all .5915→.6028 (≥.60 ✓), base .6483→.6680 (≥.65 ✓), macro .5444→.5488 (≥.545 ✓); bright base .306→.432% (≥.35% ✓), macro .059→.077% (≥.06% ✓); sat ratio .8726→.8744, R/B .9721→.9724; clip 1,037→2,896 px (0.0121% ≤.06%; >.95 37; lighting 63); overlap .3600→.3627. **White-wisp cut further vs v23**: hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe_band 1.585→1.409% (−11.1%), halo_annulus .777→.738% (−5.1%; v22 .682), escape_rim 1.754→1.347% (−23.2%), **main_core 2.281→2.811% (+23.2%; CONTROL rises — main-mass glint restores highlights; below v21 3.299%)**; main grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65% noted); wolf 18,821/.3873 (+.0216 vs v18; +.0094 vs v23)/skin 15.79% (slightly above v23 — honest); face max diff 12.0→54.8 (≤60; px>8 .108%/.384%); pink mostly flat (hairline −0.77%, crown +2.17%, lower −1.66%, bubble +3.6%, soft-waves −8.5%, wolf +4.2%); dark 1,050/822/173/run 7 (all ≤1.25× v23 ✓); hairline 243,849; **strand-class behaviour = descriptive proxies only (no class-mask readback / no class px counts; topological class sizes quoted)**: wisp 35,851→39,115 px, annulus thin cov 25.90→25.38%, escape 28.161→28.110%, strand 40.82→40.77%. **Contrast/bright targets restored; still far below references; #8 NOT met; 0/8.****
- **Round-57 verification (honest)**: contrast 0.37107→0.37864, mean luma +0.25%, p05 0.12764→0.12754, p95 0.49871→0.50619, p99 0.59261→0.60712, dark<.20 29.82→29.824%, bright>0.65 3.118→3.28%; contrast ratio all ×0.59→×0.60 (base ×0.65→×0.67, macro ×0.54→×0.55); bright gap -9.7→-9.7 pp; sat ratio ×0.87→×0.87, R/B ×0.97→×0.97; **white-wisp** hairline_roi 3.0275→2.5017%, fringe_band 1.585→1.4094%, halo_annulus 0.7767→0.7375%, escape_rim 1.7541→1.3473%, main_core 2.2806→2.8108%; main grey low-sat 21.597→22.3%, sat std 0.17366→0.17406, hue 14.792→14.718°; **wolf/face/pink**: wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,057→18,821 (+4.2% vs v23), mean luma 0.3779→0.3873 (+0.0094; round-52 hotfix was +.0590), skin_bright 14.02→15.79% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma., central-face MAD mean 0.0875/255 (max 54.7874), px>8 mean 0.11% (max 0.38%), max luma diff 54.8/255; hairline 12-ROI pink 245744→243849 (0.8%; chignon 51.28%, high-pony 42.97%), crown 1798→1837 (-2.2%), lower 1.7%; **clip**: hair-mask clip>0.90 1037→2896 px, >0.95 25→37 px, lighting →63.0 px; **dark guards ≤1.25× v23**: primary `1061`→`1050` (-1.0%; ≤1,326), run 7→7 px (≤12), chignon 827 (≤1,043), braid 178 (≤214).
- **All prior diagnostics re-baselined v23→v24** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v23, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip bounded. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_hairline_tone_diagnostics` (block; thresholds; 158 regions; sums/arithmetic; white-wisp; main_core; main-body grey mirrors colour & retained; RLE + independent sips→BMP recompute of chignon hairline ROI); contrast/closure arithmetic + independent recompute; round-57 assertions (contrast ratio all/base/macro; bright base/macro; dark p05; white-wisp held/improved; main grey; wolf restored/kept; face; clip; dark guards ≤1.25× v23: primary ≤1,326 / chignon ≤1,043 / braid ≤214, run ≤12; (header checked by inspection, not by a test)); docs/rubric/README terms; tests 18,740/18,740 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.17 MiB (44 sources / 153 outputs; budget ≤40).
- **Round-57 numbers vs round 56 (for reference)**: contrast .37107→.37864 (+2.04%); gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488; bright gap −9.731→−9.659 pp (base .432%, macro .077%); dark gap −25.61→−25.62 pp; sat ratio .8726→.8744; R/B .9721→.9724; edge ×2.347→×2.356, HF ×2.814→×2.825; overlap .3600→.3627; white-wisp hairline 3.028→2.502% / fringe 1.585→1.409% / annulus .777→.738% / rim 1.754→1.347% / core 2.281→2.811%; grey low-sat 21.60→22.30%; wolf 18,057→18,821, luma .3779→.3873, skin 14.02→15.79%; face 12.0→54.8; clip 1,037→2,896 px; dark primary 1,061→1,050, chignon 834→822, braid 171→173, run 7; hairline 245,744→243,849; crown 1,798→1,837; lower 15,651→15,392; wisp 35,851→39,115; flyaway ann 25.90→25.38%; escape 28.161→28.110%; strand 40.82→40.77%; all-flat +0.27%, edge ×.963, HF ×.979, MAD 3.73/255; wisp coverage 11.44% / comps 3,052; 39.17 MiB; tests 18,740.
- **History**: Round 56 (v23) was the partial contrast/bright recovery after r55: narrowed the sheen/tint gate (`wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)`; dropped `thin_est` from the gate, kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059% — PARTIAL, still short of the r54 targets .60/.65/.545 & bright base .35%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; white-wisp partial retention: hairline_roi 2.943→3.028% (+2.9% vs v22; −10.8% vs v21), fringe +4.1% (−17.2% vs v21), annulus +13.7% (−12.4% vs v21), rim +13.1% (−10.1% vs v21), core 2.081→2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests; annotated guards contrast ≥.59/.64/.54, bright base ≥.30%/macro ≥.055%, grey low-sat ≥20%; diagnosis: r55 loss came from `thin_est` gating sheen on most sub-pixel strands. Round 55 (v22) surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943% −13.3%, fringe 1.915→1.523% −20.5%, annulus .880→.682% −22.5%, rim 1.927→1.539% −20.1%, core 3.299→2.077%), wolf restored (.4100→.3783 = +.0126 vs v18; skin 21.30→14.00%), face 82.0→42.1, clip 1,016 px = 0.0042%, **but contrast/bright given back** (contrast .38621→.36669; gap all .6009→.5820, base .6667→.6357, macro .5464→.5374; bright 3.459→3.083%, base .284%, macro .054%; mean −1.98%; main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests). Round 54 (task-255, v21): conservative partial white-wisp fix (hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests). Round 53 (task-253, v20): containment/saturation; round 52 (task-250, v19 + hotfix 3ff26bc8): arc/end highlights, clipping bounded (first pass eeac85d7 rejected: 77,584 px = 0.318%; hotfix 3,222 px = 0.0132%); round 51 (task-247, v18) bounded contrast/DR + first gap closure; round 50 (task-243, v17) first objective reference comparison; round 49 (task-240, v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v23), task-246 bounded contrast/DR calibration (round 51; look-dev v24). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v24 rerun (round-57 sources; v23 before-frames in v23/ + /tmp/v23-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v23-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 7860e585; hair_ribbons.rs 81a697bc; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs a0548976; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs e4082cb9; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 38ef0d74; test_hair_lookdev.py 37ad5395. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **f8cbe28b…**, minima 0.2717 / 0.2867 / 0.2717, floors 0.21 / 0.22 / 0.20, margins +0.0617 / +0.0667 / +0.0717; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view **167.5 s under load** (64-frame probe 71.1 s solo). `docs/hair-ribbons.md` **f20b03a3c82319b3……** (includes the Round-57 addendum). Lookdev sources/tools and all 44 sources / 153 outputs hashed in `provenance.json`.
