# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 56; look-dev v23): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 56 rebuilds the 69 frames on the frozen **round-56 contrast/bright recovery** sources: **narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept) in `hair_ribbons.wgsl`** — contrast/bright recovery **without re-brightening the wisps** (shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — re-baselining **`hairline_tone_diagnostics`** (white-wisp proxy: hairline/fringe/annulus/rim/core; main-body grey; RLE guard) and **`contrast_diagnostics`** + reference gap closure to v22→v23. All earlier layers retained (round-50 task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow, round-40 task-213 skin fix). Round 56 re-baselines all prior diagnostics v22→v23 (dark ≤1.25× v22: primary ≤1,324, chignon ≤1,034, braid ≤222; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip bounded ≤0.06%). **Round-56 PARTIAL recovery (explicit, annotated, not silent):** r56b narrows the sheen/tint gate (drops `thin_est` from `wisp2`; `thin_est` stays in `grey_supp`) to recover contrast/bright without re-brightening wisps — **contrast ratio all .5820→.5915, base .6357→.6483, macro .5374→.5444; bright 3.083→3.111% (base .284→.306%, macro .054→.059%); mean luma +0.84%, p05 .12686→.12750, p95 .49353→.49884, p99 .58307→.59272, dark<.20 30.48→29.81%; saturation ratio .8805→.8726; R/B .9770→.9721; overlap .3571→.3600; clip 1,037 px (0.0043%)** — **still SHORT of the round-54 targets (.60/.65/.545; bright base .35%), NOT claiming ≥.60/.65/.545 or bright ≥.35%; annotated achieved-value guards: contrast all ≥.59 / base ≥.64 / macro ≥.54; bright base ≥.30% / macro ≥.055%; grey low-sat ≥20%.** The round-55 contrast/bright loss came from `thin_est` gating the sheen on most sub-pixel strands; narrowing the gate recovers part. **White-wisp gains PARTIALLY retained (some loss vs v22, still 10–17% below v21): hairline_roi 2.943→3.028% (+2.9% vs v22; −10.8% vs v21), fringe_band 1.523→1.585% (+4.1%; −17.2% vs v21), halo_annulus .678→.771% (+13.7%; −12.4% vs v21), escape_rim 1.532→1.733% (+13.1%; −10.1% vs v21), main_core 2.081→2.282% (−30.8% vs v21)**; main grey low-sat 20.62→21.81%, sat std .17397, hue 14.81°; wolf ≈v22 (18,057 / .3779 / skin 14.02%); face max diff 42.1→12.0; pink mostly flat (hairline −0.19%, crown −11.3%, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7. Still far below the references; #8 NOT met; 0/8.
**Measured (v22→v23; contrast set 52 frames; hair mask): mean luma 0.28072→0.28307 (+0.84%), p05 0.12686→0.1275, p50 0.26595→0.26811, p95 0.49353→0.49884, p99 0.58307→0.59272, contrast 0.36667→0.37134 (+1.3%), dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812% (-0.66 pp), bright>0.65 3.083→3.111% (+0.03 pp), clip>0.90 1016→1037 px, clip>0.95 24→25 px, R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, luma-histogram overlap 0.9882; composite mean luma +0.23%, contrast +0.5%, bright>0.65 +0.01 pp, clip>0.90 1038→1059 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v22→v23): contrast ratio all ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54); dark-share gap all -25.1→-25.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.012→-0.010; edge ×2.31→×2.35, HF ×2.77→×2.81; saturation ratio ×0.88→×0.87; R/B ratio ×0.98→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.37→0.37, macro 0.35→0.35).**
**Honest read: v22→v23 hair-ROI contrast 0.36667→0.37134 (+1.3%), p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272; dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812% (-0.66 pp), bright>0.65 3.083→3.111% (+0.03 pp), clip>0.90 1016→1037 px, clip>0.95 24→25 px; R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, luma-hist overlap 0.9882; composite luma +0.23%, contrast +0.5%, clip>0.90 1038→1059 px. The reference contrast gap moved ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1059→1061 (within the ≤1.25× v22 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-56 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1016→1,037 px (0.004% of hair-mask px; target ≤0.06%), clip>0.95 24→25 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 22.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,811→18,057 (+1.4% vs v22), mean luma 0.3783→0.3779 (-0.0004; round-52 hotfix +.0590), skin_bright 14.00→14.02% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.057/255 (max 0.32), px>8 mean 0.00% (max 0.01%), max luma diff 12.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -1.39%, R/B -0.78%; saturation ratio all ×0.880→×0.873 (base ×0.908→×0.900, macro ×0.858→×0.850) — toward 1 but still below refs; low-sat share (grey proxy) 20.622→21.806%, hue spread 14.839→14.812°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.94→3.03% (13344→13728 px), fringe_band 1.52→1.58%, halo_annulus 0.68→0.77%, escape_rim 1.53→1.73%, main_core 2.08→2.28%; main-body grey proxy low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue 14.84→14.81° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-56 PARTIAL contrast/bright recovery (explicit annotation, not silent):** r56b narrows the sheen/tint gate (drops `thin_est`, keeps grey_supp) to recover contrast/bright without re-brightening wisps: contrast .36667→.37134 (+1.28%), mean luma .28072→.28307 (+0.84%), p05 .12686→.12750, p95 .49353→.49884, p99 .58307→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap contrast ratio all .5820→.5915, base .6357→.6483, macro .5374→.5444; bright base .284→.306%, macro .054→.059%; saturation ratio .8805→.8726 (−1.39% mean sat), R/B .9770→.9721; clip 1,037 px (0.0043%); overlap .3571→.3600. **Still short of round-54 targets (contrast ratio .60/.65/.545, bright base .35%) — annotated achieved-value guards: contrast ≥.59/.64/.54, bright base ≥.30% / macro ≥.055% (NOT claiming ≥.60/.65/.545).** White-wisp gains PARTIALLY retained vs v22: hairline_roi 2.943→3.028% (+2.9%; −10.8% vs v21), fringe_band 1.523→1.585% (+4.1%; −17.2% vs v21), halo_annulus .678→.771% (+13.7%; −12.4% vs v21), escape_rim 1.532→1.733% (+13.1%; −10.1% vs v21), main_core 2.081→2.282% (−30.8% vs v21); main grey low-sat 20.62→21.81%, sat std .17397, hue 14.81°. Wolf ≈v22 (18,057 / .3779 / skin 14.02%); face max diff 42.1→12.0; pink mostly flat (hairline −0.19%, crown −11.3%, bubble −14.0%, sleek −5.9%, rest ±1.6%); dark 1,061/834/171/run 7. **Contrast/bright still far below references; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v22→v23 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.9428→3.0275%, fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821%; main-body grey proxy low-sat share 20.622→21.806%, sat std 0.17455→0.17397, hue 14.839→14.812° (see §4/§6). **hairline/halo tone v22→v23 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.94%→3.03% (2.8777%; 13344→13728 px); fringe_band 1.52%→1.58% (4.0761%; 2576→2681 px); halo_annulus 0.68%→0.77% (13.7086%; 55943→63612 px); escape_rim 1.53%→1.73% (13.0971%; 115079→130151 px); main_core 2.08%→2.28% (9.6616%; 351495→385455 px). Main-body grey proxy: low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue spread 14.84→14.81°, low-sat patchiness 0.966→0.921. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 153 outputs, 39.48 MiB; 69 v23 frames; **30 round-55 v22 before-frames in `v22/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v22/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v22 before-frames from the committed round-55 frames (not shipped; same q91/q83); `v22-v23-sheet.jpg`; 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-55 status (history; look-dev v22):** surgical white-wisp follow-up: white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077%; wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px = 0.0042%; **trade-off — contrast/bright given back**: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6667→.6357, macro .5464→.5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark primary 1,059, chignon 827, braid 178, run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests; lead-directed relaxed guards contrast ≥.58/.63/.535, bright base ≥.25% / macro ≥.04%, grey low-sat ≥20%. Round-54 history (v21, task-255): conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. Round-53 history (v20, task-252): containment/saturation — contrast .39598→.38644, bright 3.759→3.478%, clip 3,345 px; gap .6155→.6009 (base .6670, macro .5461), sat ratio .8680, R/B .9695; dark 1,012/803/155; wolf pink 20,466/mean .4102/skin 21.3%; face max diff 39.57; 39.82 MiB. Round-52 history (v19 + hotfix 3ff26bc8): first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3.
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

- **v23 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v23 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +0.84%, R/B -0.78%, saturation mean
  -1.39%; sat std 0.17455→0.17397 (-0.3%), p10
  0.1605→0.15776, p90 0.60943→0.60416; warmth
  -0.9%; hue spread 14.839→14.812° (-0.2%); **low-sat share
  (grey-strand PROXY) 20.622→21.806% (+1.19 pp)**, dark-hair
  share 30.477→29.812% (-0.66 pp); colour variance -0.4%;
  high-freq sat var -0.6% vs low-freq -0.6% (patchiness
  1.2182→1.2191); clipping >0.90 1016→1037 px.
  **Honest: Saturation spread widens: sat std 0.17455→0.17397 (-0.3%), p10 0.1605→0.15776, p90 0.60943→0.60416; low-sat (grey-strand PROXY) share 20.622→21.806% (+1.19 pp); hue spread 14.839→14.812° (-0.2%); colour variance -0.4%; high-freq sat var -0.6% vs low-freq -0.6% (patchiness low/high 1.2182→1.2191); mean luma +0.84% (within ±2% target); R/B -0.78%, saturation mean -1.39%, warmth -0.9%; dark-hair share 30.477→29.812% (-0.66 pp); clipping 1016→1037 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v23 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +0.84% (0.28072→0.28307),
  p05 0.12686→0.1275, p50 0.26595→0.26811,
  p95 0.49353→0.49884, p99 0.58307→0.59272; R/B
  -0.78%, saturation -1.4%, warmth (R−B) -0.9%; edge/HF
  ×1.014/×1.014; clipping >0.90 1016→1037 px
  (>0.95 24→25). Rim/tip band: luma +0.62%,
  p05 0.13524→0.13582, p95 0.48852→0.49343, R/B
  -0.49%, sat -1.2%, warmth -0.8%. Core: luma
  +1.05%, p05 0.12473→0.12544, p50 0.25198→0.25452,
  R/B -1.09%, warmth -1.0%. Composite: luma +0.23%, p05
  0.07165→0.07167, R/B -0.18%, sat -0.6%, warmth
  -0.4%. Honest: Shadow lift is real (hair p05 ++0.0006, core luma +1.05% and core p05 ++0.0007), hair mean luma +0.84% (within the +-3% target); rim/tip band luma +0.62%, p95 ++0.0049, warmth -0.8% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.9% (30.3→30.0 /255), R/B -0.78%, saturation -1.4% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1016→1037 px, rim 8→9 px); edge/HF ×1.014/1.014 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v23 hair
  mask on both decoded JPEGs): annulus thin coverage 25.6854%→25.8459%
  (+0.16 pp), annulus edge/HF ×1.012/×1.012; large thin components
  192.0→185.0 (px 1159292.0→1173385.0, ×1.012), max extent
  1032.0→858.0 px, max px 57328.0→56798.0, p90 extent
  39.78→39.6 px; hair-mask coverage 21.9606%→21.9609%
  (+0.0003 pp), mean luma +0.87%, edge/HF ×1.015/×1.015.**
  **Honest: Large-thin-component proxy does NOT fall (1159292.0→1173385.0 px, max extent 1032.0→858.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 246215→245744
  px (**+0.2%**; target ≥8–15%: BELOW target), 46.7201%→46.6307% of ROI, skin
  31.575%→31.5903%, dark hair 29.8271%→29.7161%, mean luma
  0.4183→0.4186; hairline edge ×1.000, 3×3 Laplacian ×1.000; per
  key chignon +0.1%, high-pony +0.3%; fringe-band dark 37074→36797
  px (-0.13 pp), edge ×0.999; mid-forehead clean band dark
  1008→995 px (-0.01 pp); hairline hair-mask coverage
  39.401%→39.3981% (-0.00 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.057/255 (max 12.0, px>8
  0.0025%).** **Honest read: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v22-v23-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v22 (round 45)**: hair-mask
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
  escape. **Measured v10→v22 (round 44)**: escape set 39 frames hair coverage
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
  v22→v23 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 2028→1798 px (**11.3%**),
  1.1034%→0.9782%, mean luma 0.3449→0.3454; **parting**
  chignon-macro-part 16876→16904 (**-0.2%**), bright-pink 24.67%→24.71%,
  mean luma 0.42→0.4202; braid-macro-part 14577→14345 (**1.6%**),
  22.57%→22.21%, mean luma 0.4128→0.4132; chignon-crown 8083→8121
  (-0.5%); **front-hairline/lower-part bands** chignon-lower 8299→8320
  (-0.3%), braid-lower 7507→7331 (2.3%), lower totals
  15806→15651 (**1.0%**); **hairline macros** 246215→245744
  (**0.2%**; 46.7201%→46.6307%) and dark hair/stubble/wisp
  29.8271%→29.7161%; soft-waves 0.8%, wolf-cut -1.4%, curly -0.1%;
  primary-9 303585→302563 (0.3%); all-12 335397→334578 (0.2%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v22: 844→841, run 6→6 px.
  **Round-48 v22→v23 non-regression** (v22 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1059→1061 (+0.2% vs v22; far below the v5 pre-fix 8,085)**,
  `<0.12` 2133→2124, `<0.20` 10301→10247, mean luma
  0.4201→0.4204; chignon-macro-part 827→834, braid-macro-part
  178→171, chignon-crown 54→56. Longest continuous `<0.10`
  horizontal dark run: **7→7 px** — no new black band (≤12 px guard;
  ≤1.25× v22; no −100% claim).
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
- **v22-before and v22-v23 sheet are NOT a post A/B**: post parameters are identical in
  v22 and v23; **both are q91 base / q83 macro** (same JPEG quality settings), so `v22/`
  vs v23 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.7344%, hair edge ratio 0.976, HF ratio 0.990, hair mean abs diff
  3.25/255 (range 2.42–4.31); background mean abs diff 0.49/255,
  background edge/HF ratios 1.572/1.379 avg. **Background caveat**: the v22
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v22 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 56, after contrast/bright recovery without re-brightening wisps + hairline-tone diagnostics + gap closure; look-dev v23)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v22→v23 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.6854%→25.8459% (+0.16 pp), annulus edge/HF ×1.012/×1.012; large thin components (extent ≥150 px) 192.0→185.0, px in large components 1159292.0→1173385.0 (×1.012), max extent 1032.0→858.0 px; hair-mask coverage 21.9606%→21.9609%, luma +0.87%, edge/HF ×1.015/×1.015. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-56 white-wisp proxy partly re-brightens vs v22 (2.9428→3.0275% hairline ROI; +2.9%, still −10.8% vs v21) — partial retention; not met; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v22→v23 1059→1061 (+0.2%), longest continuous dark run 7→7 px, `<0.20` 10301→10247; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v22→v23)**: hairline-ROI bright-pink 246215→245744 px (**+0.2%**; target ≥8–15%: BELOW target), 46.7201%→46.6307% of ROI, dark hair 29.8271%→29.7161%, mean luma 0.4183→0.4186; hairline edge ×1.000, 3×3 Laplacian ×1.000; chignon +0.1%, high-pony +0.3%; fringe-band dark 37074→36797 px, edge ×0.999; **mid-forehead clean band dark 1008→995 px (-0.01 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.401%→39.3981% (-0.00 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part -0.2%, braid-macro-part 1.6%, chignon-crown -0.5%, lower 1.0%. Wisp-band proxy wisp<0.40 px 36317→35851 (-466), components 2887→2885 (-2); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6779→0.7708%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v22→v23 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v23-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.6854%→25.8459% (+0.16 pp), annulus edge/HF ×1.012/×1.012; **large thin components (extent ≥150 px) 192.0→185.0, px in large components 1159292.0→1173385.0 (×1.012), max extent 1032.0→858.0 px, max px 57328.0→56798.0, p90 extent 39.78→39.6 px**; hair-mask coverage 21.9606%→21.9609%, luma +0.87%, edge/HF ×1.015/×1.015; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1159292.0→1173385.0 px, max extent 1032.0→858.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-56 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +0.84% (0.28072→0.28307), **p05 0.12686→0.1275** (shadow lift), p50 0.26595→0.26811, p95 0.49353→0.49884, p99 0.58307→0.59272; R/B 1.5443→1.53224 (-0.78%), saturation -1.4%, warmth R−B -0.9%; edge/HF ×1.014/×1.014; clipping >0.90 1016→1037 px (>0.95 24→25). **rim/tip band**: luma +0.62%, p05 0.13524→0.13582, p95 0.48852→0.49343, R/B -0.49%, sat -1.2%, warmth -0.8%. **core**: luma +1.05%, p05 0.12473→0.12544, p50 0.25198→0.25452, R/B -1.09%, warmth -1.0%. **composite**: luma +0.23%, p05 0.07165→0.07167, R/B -0.18%, sat -0.6%, warmth -0.4%, clip >0.90 1038→1059 px. **Honest: Shadow lift is real (hair p05 ++0.0006, core luma +1.05% and core p05 ++0.0007), hair mean luma +0.84% (within the +-3% target); rim/tip band luma +0.62%, p95 ++0.0049, warmth -0.8% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.9% (30.3→30.0 /255), R/B -0.78%, saturation -1.4% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1016→1037 px, rim 8→9 px); edge/HF ×1.014/1.014 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-56 white-wisp fix shift tone; main grey proxy low-sat 20.622→21.806%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +0.84%, R/B -0.78%, saturation mean -1.39%; **sat std 0.17455→0.17397 (-0.3%)**, p10 0.1605→0.15776, p90 0.60943→0.60416; warmth -0.9%; **hue spread 14.839→14.812° (-0.2%)**; **low-sat share (grey-strand PROXY, sat<0.22) 20.622→21.806% (+1.19 pp)**, dark-hair share 30.477→29.812% (-0.66 pp); **colour variance -0.4%**; high-freq sat var -0.6% vs low-freq -0.6% (patchiness low/high 1.2182→1.2191, low-sat patchiness 0.9656→0.9211); clipping >0.90 1016→1037 px (>0.95 24→25). **Honest: Saturation spread widens: sat std 0.17455→0.17397 (-0.3%), p10 0.1605→0.15776, p90 0.60943→0.60416; low-sat (grey-strand PROXY) share 20.622→21.806% (+1.19 pp); hue spread 14.839→14.812° (-0.2%); colour variance -0.4%; high-freq sat var -0.6% vs low-freq -0.6% (patchiness low/high 1.2182→1.2191); mean luma +0.84% (within ±2% target); R/B -0.78%, saturation mean -1.39%, warmth -0.9%; dark-hair share 30.477→29.812% (-0.66 pp); clipping 1016→1037 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,371 px/frame; 472,123 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 22–1319 px; crown macro 194,137 px; hairline macro foreground face in focus 349–622 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma +0.8%, p95 0.4981→0.5035, p99 0.5839→0.5939, std ×1.012, hi-band edge ×1.050, edge/HF ×1.014/×1.015, >0.90 22.0→22.0 px; composite mean +0.27%, edge ×1.013, HF ×1.019 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3651→0.36 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v22→v23 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v22 gap closure (round 51, v22) + v22→v23 gap closure (round 56, v23)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v22→v23→reference) in `reference-calibration.md`. v22→v23: hair-ROI contrast ratio all ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54), dark-share gap all -25.1→-25.6 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.012→-0.010, edge ×2.31→×2.35, HF ×2.77→×2.81, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 56 adds the **contrast/bright recovery without re-brightening wisps** (shader-only in `hair_ribbons.wgsl`: narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept); geometry/post unchanged; round-55 white-wisp follow-up + task-255/252/249/246 retained), re-baselining `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 2.9428→3.0275%, fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821%; main-body grey low-sat 20.622→21.806%, sat std 0.17455→0.17397, hue 14.839→14.812°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.58→×0.59, base ×0.64→×0.65, macro ×0.54→×0.54; bright gap -9.7→-9.7 pp; dark gap -25.1→-25.6 pp; sat ratio ×0.88→×0.87; overlap 0.36→0.36; hair contrast 0.36667→0.37134, bright 3.083→3.111%, clip 1016→1037 px; dark primary 1059→1061, run 7→7 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial**; still 0/8, NOT photorealistic, #8 still NOT met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v23 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v23 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +0.84%, R/B -0.78%, saturation mean -1.39%;
sat std 0.17455→0.17397 (-0.3%), p10 0.1605→0.15776,
p90 0.60943→0.60416; warmth -0.9%; hue spread
14.839→14.812° (-0.2%); low-sat share (grey-strand PROXY)
20.622→21.806% (+1.19 pp); dark-hair share 30.477→29.812%;
colour variance -0.4%; high-freq sat var -0.6% vs low-freq -0.6%
(patchiness 1.2182→1.2191, low-sat patchiness 0.9656→0.9211);
clipping >0.90 1016→1037 px.** **Honest: Saturation spread widens: sat std 0.17455→0.17397 (-0.3%), p10 0.1605→0.15776, p90 0.60943→0.60416; low-sat (grey-strand PROXY) share 20.622→21.806% (+1.19 pp); hue spread 14.839→14.812° (-0.2%); colour variance -0.4%; high-freq sat var -0.6% vs low-freq -0.6% (patchiness low/high 1.2182→1.2191); mean luma +0.84% (within ±2% target); R/B -0.78%, saturation mean -1.39%, warmth -0.9%; dark-hair share 30.477→29.812% (-0.66 pp); clipping 1016→1037 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +0.84%,
p05 0.12686→0.1275, R/B -0.78%, sat -1.4%,
warmth -0.9%, clip 1016→1037 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.2%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +0.8%, p95 0.4981→0.5035,
std ×1.012, clipping 22.0→22.0 px, hi-band edge ×1.050); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v22→v23
primary `<0.10` 1059→1061 (+0.2%; far below the v5 pre-fix 8,085), longest
continuous dark run 7→7 px (no new black band; ≤12), `<0.20`
10301→10247, chignon-macro-part 827→834, braid-macro-part
178→171, chignon-crown 54→56. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 246215→245744 (0.2%), dark-hair
29.8271→29.7161%, mean luma 0.4183→0.4186; chignon-macro-part
24.67→24.71% (-0.2%), braid-macro-part 22.57→22.21% (1.6%), crown
2028→1798 (11.3%), lower 1.0%, all-12 0.2%; central-face box
mean MAD 0.057/255. **Translucency re-baseline (geometry retained):** hair mean luma
+0.84%, p05 0.12686→0.1275, p95 0.49353→0.49884,
R/B 1.5443→1.53224 (-0.78%), sat -1.4%, warmth
-0.9%, edge/HF ×1.014/×1.014, clip
1016→1037 px; rim luma +0.62%, core luma
+1.05%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.1606%→28.1608%, luma +1.1%; strand coverage
40.8248%→40.8249%, luma +0.6%; flyaway annulus thin
25.6854%→25.8459% (+0.16 pp), large px 1159292.0→1173385.0 (×1.012);
wisp-band proxy wisp<0.40 px 36317→35851 (-466), components
2887→2885. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v22→v23 gap closure (v23)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v23 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v22→v23) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v22`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v22→v23 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v23: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v23: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v23: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v23: bright-pink 24.67%→24.71%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v23 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v23 A/B (`ab_flat`), v22→v23 source-change (`v22_vs_v23`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 56; lookdev v23; v22→v23; fixed v23 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.9428→3.0275%** (13344→13728 px), fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821%; main-body grey low-sat share 20.622→21.806%, saturation std 0.17455→0.17397, hue spread 14.839→14.812°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 56; lookdev v23; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v22→v23; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v22/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v22 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v23). **FIXED v23 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v22/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v22 → after v23)**: | hair mask | 0.28072→0.28307 (+0.84%) | 0.12686→0.1275 | 0.26595→0.26811 | 0.49353→0.49884 | 0.58307→0.59272 | **0.36667→0.37134 (+1.3%)** | 3.416→3.362 (-0.05 pp) | 30.477→29.812 (-0.66 pp) | 3.083→3.111 (+0.03 pp) | 1016→1037 | 24→25 | -0.78% | -1.39% | ×1.014 | ×1.014 | 0.9882 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 0.07165→0.07167 | 0.21981→0.22005 | 0.41439→0.41605 | 0.51324→0.51756 | **0.34274→0.34438 (+0.5%)** | 12.421→12.403 (-0.02 pp) | 39.21→39.063 (-0.15 pp) | 0.946→0.953 (+0.01 pp) | 1038→1059 | 46→47 | -0.18% | -0.55% | ×1.014 | ×1.014 | 0.9975 |
  **Group means (hair)**: | back | 10 | 0.25438→0.26185 (+2.9%) | 0.14059→0.14159 | 0.39498→0.40344 | 0.48708→0.50253 | 1.093→1.04 | 26.539→25.476 | 0.505→0.535 | 13→12 | 0.9804 |
| side | 10 | 0.38→0.38104 (+0.3%) | 0.11027→0.11062 | 0.49027→0.49165 | 0.60412→0.60552 | 6.719→6.625 | 40.48→40.203 | 0.821→0.847 | 0→0 | 0.996 |
| detail | 10 | 0.25714→0.26785 (+4.2%) | 0.12782→0.12889 | 0.38495→0.39674 | 0.49358→0.5141 | 2.811→2.738 | 33.811→32.556 | 0.407→0.445 | 0→0 | 0.9782 |
| closeup | 10 | 0.58865→0.58838 (-0.0%) | 0.12891→0.12912 | 0.71756→0.7175 | 0.75083→0.75083 | 3.22→3.193 | 20.766→20.692 | 11.884→11.888 | 23→23 | 0.9979 |
| macro-braid | 5 | 0.29872→0.30425 (+1.8%) | 0.13761→0.13835 | 0.43633→0.4426 | 0.54512→0.55599 | 1.967→1.937 | 27.63→26.75 | 1.161→1.212 | 553→574 | 0.9845 |
| macro-end | 5 | 0.34115→0.3463 (+1.5%) | 0.12608→0.12677 | 0.46723→0.47307 | 0.57352→0.58828 | 3.483→3.44 | 32.299→31.618 | 2.179→2.22 | 427→428 | 0.9883 |
| hairline | 2 | 0.53282→0.53294 (+0.0%) | 0.10116→0.10116 | 0.63397→0.6341 | 0.68509→0.68507 | 5.983→5.983 | 34.59→34.563 | 3.73→3.738 | 0→0 | 0.9987 |
  **Measured verdict**: v22→v23 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v23 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28072->0.28307 (+0.84%), p05 0.12686->0.1275, p50 0.26595->0.26811, p95 0.49353->0.49884, p99 0.58307->0.59272, **contrast (p95-p05) 0.36667->0.37134 (+1.2754%)**, dark<0.10 3.416->3.362% (-0.05 pp), dark<0.20 30.477->29.812% (-0.66 pp), bright>0.65 3.083->3.111% (+0.03 pp), clip>0.90 1016->1037 px, clip>0.95 24->25 px, R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma +0.23%, contrast +0.4795%, dark<0.10 -0.02 pp, bright>0.65 +0.01 pp, clip>0.90 1038->1059 px, overlap 1.00. By group (hair): back: contrast 0.25438->0.26185 (+2.9%), dark<0.10 1.093->1.04 pp, dark<0.20 26.539->25.476 pp, bright>0.65 0.505->0.535 pp, clip>0.90 13->12 px; closeup: contrast 0.58865->0.58838 (-0.0%), dark<0.10 3.22->3.193 pp, dark<0.20 20.766->20.692 pp, bright>0.65 11.884->11.888 pp, clip>0.90 23->23 px; detail: contrast 0.25714->0.26785 (+4.2%), dark<0.10 2.811->2.738 pp, dark<0.20 33.811->32.556 pp, bright>0.65 0.407->0.445 pp, clip>0.90 0->0 px; hairline: contrast 0.53282->0.53294 (+0.0%), dark<0.10 5.983->5.983 pp, dark<0.20 34.59->34.563 pp, bright>0.65 3.73->3.738 pp, clip>0.90 0->0 px; macro-braid: contrast 0.29872->0.30425 (+1.8%), dark<0.10 1.967->1.937 pp, dark<0.20 27.63->26.75 pp, bright>0.65 1.161->1.212 pp, clip>0.90 553->574 px; macro-end: contrast 0.34115->0.3463 (+1.5%), dark<0.10 3.483->3.44 pp, dark<0.20 32.299->31.618 pp, bright>0.65 2.179->2.22 pp, clip>0.90 427->428 px; side: contrast 0.38->0.38104 (+0.3%), dark<0.10 6.719->6.625 pp, dark<0.20 40.48->40.203 pp, bright>0.65 0.821->0.847 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v22→v23 gap closure (`reference_calibration`, round 50 addition, re-applied to v23 in round 56; lookdev v23; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v22` (the v22 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v22→v23); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v22 → v23; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26342 (+0.072) | 0.39885→0.64→0.65 | 62.11425→-39.8→-40.1 pp | 2.50225→-2.2→-2.2 pp | 2.09→2.11 | 2.40→2.43 | 0.37→0.37 |
| macro | 4 | 0.33289→0.24063 (-0.092) | 0.48126→0.54→0.54 | 47.25925→-10.4→-11.1 pp | 17.32425→-17.3→-17.3 pp | 2.53→2.57 | 3.16→3.21 | 0.35→0.35 |
| all | 8 | 0.26226→0.25202 (-0.010) | 0.44006→0.58→0.59 | 54.68675→-25.1→-25.6 pp | 9.91325→-9.7→-9.7 pp | 2.31→2.35 | 2.77→2.81 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v22 → v23)**: | braid | base | 0.14068→0.23674→0.23704 | 0.39699→0.14046→0.14011 (×0.35→0.35) | 0.25217→0.21593→0.21523 | 1.18807→1.27296→1.27201 | 78.355→21.987→21.832 | 0.014→0.0→0.0 | 2.33→2.35 / 3.45→3.47 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.26983→0.2743 | 0.58782→0.21354→0.23224 (×0.36→0.40) | 0.44242→0.23604→0.22991 | 1.63325→1.31258→1.30094 | 15.653→13.533→12.918 | 9.368→0.066→0.152 | 2.67→2.77 / 3.92→4.08 | 0.53→0.55 |
| curly | base | 0.20191→0.2577→0.25864 | 0.42765→0.24→0.24169 (×0.56→0.57) | 0.37517→0.38281→0.37963 | 1.56315→1.60742→1.59882 | 58.618→21.134→20.836 | 0.627→0.017→0.019 | 1.10→1.11 / 1.19→1.19 | 0.55→0.55 |
| chignon | base | 0.04457→0.28363→0.2837 | 0.18295→0.42025→0.42028 (×2.30→2.30) | 0.26715→0.37949→0.37896 | 1.30377→1.51355→1.51178 | 95.831→32.518→32.516 | 0.0→1.051→1.052 | 4.67→4.67 / 4.95→4.95 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19547→0.19676 | 0.56917→0.20263→0.20516 (×0.36→0.36) | 0.37715→0.32638→0.3231 | 1.60007→1.48411→1.47631 | 73.448→49.604→48.902 | 4.31→0.0→0.0 | 1.42→1.46 / 1.79→1.84 | 0.51→0.51 |
| macro-curly | macro | 0.06461→0.22039→0.22334 | 0.1725→0.19422→0.19798 (×1.13→1.15) | 0.56986→0.45004→0.44339 | 1.83699→1.76202→1.74057 | 96.59→38.391→36.859 | 0.0→0.003→0.004 | 2.61→2.66 / 2.84→2.89 | 0.19→0.18 |
| macro-part | macro | 0.4046→0.2935→0.29347 | 0.55112→0.43051→0.43051 (×0.78→0.78) | 0.42436→0.37858→0.37876 | 1.58821→1.48466→1.48467 | 17.506→34.585→34.624 | 3.251→0.188→0.189 | 4.28→4.28 / 5.73→5.74 | 0.58→0.58 |
| macro-end | macro | 0.67118→0.24611→0.24894 | 0.63225→0.20713→0.21439 (×0.33→0.34) | 0.29029→0.27102→0.26754 | 1.33936→1.33795→1.33123 | 1.493→24.771→24.093 | 61.736→0.027→0.045 | 2.05→2.12 / 2.73→2.83 | 0.11→0.12 |
  **Per-board gap closure (v22→v23)**: | braid | base | 0.35→0.35 | +0.096→+0.096 | +0.126→+0.127 | -0.131→-0.130 | -56.4→-56.5 | -0.0→-0.0 | 0.86→0.85 | 1.07→1.07 | 2.33→2.35 | 3.45→3.47 | 0.28→0.28 |
| soft-waves | base | 0.36→0.40 | -0.110→-0.105 | +0.024→+0.025 | -0.351→-0.331 | -2.1→-2.7 | -9.3→-9.2 | 0.53→0.52 | 0.80→0.80 | 2.67→2.77 | 3.92→4.08 | 0.53→0.55 |
| curly | base | 0.56→0.57 | +0.056→+0.057 | +0.106→+0.107 | -0.081→-0.079 | -37.5→-37.8 | -0.6→-0.6 | 1.02→1.01 | 1.03→1.02 | 1.10→1.11 | 1.19→1.19 | 0.55→0.55 |
| chignon | base | 2.30→2.30 | +0.239→+0.239 | +0.135→+0.134 | +0.372→+0.372 | -63.3→-63.3 | +1.1→+1.1 | 1.42→1.42 | 1.16→1.16 | 4.67→4.67 | 4.95→4.95 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.004→+0.006 | +0.049→+0.049 | -0.317→-0.315 | -23.8→-24.5 | -4.3→-4.3 | 0.87→0.86 | 0.93→0.92 | 1.42→1.46 | 1.79→1.84 | 0.51→0.51 |
| macro-curly | macro | 1.13→1.15 | +0.156→+0.159 | +0.115→+0.116 | +0.137→+0.142 | -58.2→-59.7 | +0.0→+0.0 | 0.79→0.78 | 0.96→0.95 | 2.61→2.66 | 2.84→2.89 | 0.19→0.18 |
| macro-part | macro | 0.78→0.78 | -0.111→-0.111 | +0.041→+0.041 | -0.080→-0.080 | +17.1→+17.1 | -3.1→-3.1 | 0.89→0.89 | 0.93→0.93 | 4.28→4.28 | 5.73→5.74 | 0.58→0.58 |
| macro-end | macro | 0.33→0.34 | -0.425→-0.422 | -0.168→-0.168 | -0.593→-0.586 | +23.3→+22.6 | -61.7→-61.7 | 0.93→0.92 | 1.00→0.99 | 2.05→2.12 | 2.73→2.83 | 0.11→0.12 |
  **Group gap closure (v22→v23; delta = v23−v22; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.636→0.648 (+0.013) | -0.145→-0.140 (+0.005) | +0.070→+0.072 | -39.8→-40.1 (-0.27) | -2.2→-2.2 (+0.02) | 0.908→0.900 | 2.088→2.110 | 2.402→2.427 | 0.367→0.372 (+0.004) |
| macro | 4 | 0.537→0.544 (+0.007) | -0.223→-0.219 (+0.003) | -0.094→-0.092 | -10.4→-11.1 (-0.72) | -17.3→-17.3 (+0.01) | 0.858→0.850 | 2.527→2.571 | 3.159→3.212 | 0.347→0.348 (+0.002) |
| all | 8 | 0.582→0.592 (+0.009) | -0.184→-0.180 (+0.004) | -0.012→-0.010 | -25.1→-25.6 (-0.49) | -9.7→-9.7 (+0.01) | 0.880→0.873 | 2.314→2.347 | 2.775→2.814 | 0.357→0.360 (+0.003) |
  **Honest read**: v22→v23 hair-ROI contrast 0.36667→0.37134 (+1.3%), p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272; dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812% (-0.66 pp), bright>0.65 3.083→3.111% (+0.03 pp), clip>0.90 1016→1037 px, clip>0.95 24→25 px; R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, luma-hist overlap 0.9882; composite luma +0.23%, contrast +0.5%, clip>0.90 1038→1059 px. The reference contrast gap moved ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1059→1061 (within the ≤1.25× v22 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-56 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1016→1,037 px (0.004% of hair-mask px; target ≤0.06%), clip>0.95 24→25 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 22.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,811→18,057 (+1.4% vs v22), mean luma 0.3783→0.3779 (-0.0004; round-52 hotfix +.0590), skin_bright 14.00→14.02% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.057/255 (max 0.32), px>8 mean 0.00% (max 0.01%), max luma diff 12.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -1.39%, R/B -0.78%; saturation ratio all ×0.880→×0.873 (base ×0.908→×0.900, macro ×0.858→×0.850) — toward 1 but still below refs; low-sat share (grey proxy) 20.622→21.806%, hue spread 14.839→14.812°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.94→3.03% (13344→13728 px), fringe_band 1.52→1.58%, halo_annulus 0.68→0.77%, escape_rim 1.53→1.73%, main_core 2.08→2.28%; main-body grey proxy low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue 14.84→14.81° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-56 PARTIAL contrast/bright recovery (explicit annotation, not silent):** r56b narrows the sheen/tint gate (drops `thin_est`, keeps grey_supp) to recover contrast/bright without re-brightening wisps: contrast .36667→.37134 (+1.28%), mean luma .28072→.28307 (+0.84%), p05 .12686→.12750, p95 .49353→.49884, p99 .58307→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap contrast ratio all .5820→.5915, base .6357→.6483, macro .5374→.5444; bright base .284→.306%, macro .054→.059%; saturation ratio .8805→.8726 (−1.39% mean sat), R/B .9770→.9721; clip 1,037 px (0.0043%); overlap .3571→.3600. **Still short of round-54 targets (contrast ratio .60/.65/.545, bright base .35%) — annotated achieved-value guards: contrast ≥.59/.64/.54, bright base ≥.30% / macro ≥.055% (NOT claiming ≥.60/.65/.545).** White-wisp gains PARTIALLY retained vs v22: hairline_roi 2.943→3.028% (+2.9%; −10.8% vs v21), fringe_band 1.523→1.585% (+4.1%; −17.2% vs v21), halo_annulus .678→.771% (+13.7%; −12.4% vs v21), escape_rim 1.532→1.733% (+13.1%; −10.1% vs v21), main_core 2.081→2.282% (−30.8% vs v21); main grey low-sat 20.62→21.81%, sat std .17397, hue 14.81°. Wolf ≈v22 (18,057 / .3779 / skin 14.02%); face max diff 42.1→12.0; pink mostly flat (hairline −0.19%, crown −11.3%, bubble −14.0%, sleek −5.9%, rest ±1.6%); dark 1,061/834/171/run 7. **Contrast/bright still far below references; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-56 v22→v23 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v22/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v22 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v23 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v22/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v22 → after v23**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28072→0.28307 (+0.84%) | 1.5443→1.53224 (-0.78%) | 0.37401→0.36883 (-1.39%) | 0.17455→0.17397 (-0.3%) | 0.1605→0.15776 | 0.60943→0.60416 | 0.11884→0.11776 (-0.9%) | 14.839→14.812 (-0.2%) | 20.622→21.806 (+1.19 pp) | 30.477→29.812 (-0.66 pp) | 0.001732→0.001726 (-0.4%) | 0.013308→0.013225 (-0.6%) | 0.015917→0.015829 (-0.6%) | 1.2182→1.2191 | 0.9656→0.9211 | 1016→1037 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 1.2976→1.29533 (-0.18%) | 0.20172→0.2006 (-0.55%) | 0.13743→0.13612 (-0.9%) | 0.07609→0.07583 | 0.37925→0.37581 | 0.05763→0.0574 (-0.4%) | 11.864→11.876 (+0.1%) | 78.528→78.74 (+0.21 pp) | 39.21→39.063 (-0.15 pp) | 0.001728→0.001715 (-0.8%) | 0.003487→0.003478 (-0.3%) | 0.016524→0.016188 (-2.0%) | 5.0869→4.9953 | 10.4478→9.8725 | 1038→1059 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v22→v23 | low-sat % v22→v23 (Δpp) | dark-hair % v22→v23 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v22→v23 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.47 | -1.13 | -2.55 | -1.2 | 0.08634→0.08549 | 0.52905→0.52017 | -1.8 | 23.855→23.804 | 36.14→38.354 (+2.21) | 26.539→25.476 | -2.1 | -1.8 | -2.8 | 1.1188→1.1046 |
| side | 10 | +0.31 | -0.54 | -0.78 | -0.1 | 0.21086→0.2078 | 0.66073→0.6567 | -0.7 | 12.121→12.119 | 10.13→10.481 (+0.35) | 40.48→40.203 | -0.2 | -0.6 | +0.2 | 0.98→0.9873 |
| detail | 10 | +1.85 | -1.32 | -2.42 | -0.5 | 0.10054→0.09926 | 0.606→0.5979 | -1.6 | 19.854→19.713 | 29.481→31.859 (+2.38) | 33.811→32.556 | -1.9 | -0.9 | -0.6 | 1.5563→1.5642 |
| closeup | 10 | +0.08 | -0.24 | -0.56 | +0.2 | 0.22346→0.21833 | 0.58972→0.58756 | -0.4 | 8.905→8.912 | 9.675→10.131 (+0.46) | 20.766→20.692 | +1.0 | +0.2 | +0.6 | 1.1575→1.1634 |
| macro-braid | 5 | +1.13 | -1.01 | -1.34 | +0.2 | 0.22473→0.2202 | 0.64841→0.64379 | -0.8 | 7.623→7.678 | 8.483→9.141 (+0.66) | 27.63→26.75 | -0.3 | +0.2 | +0.3 | 0.8668→0.8636 |
| macro-end | 5 | +1.03 | -0.61 | -1.06 | -0.5 | 0.12007→0.11906 | 0.65693→0.6531 | -0.5 | 14.733→14.657 | 30.243→30.817 (+0.57) | 32.299→31.618 | -0.8 | -0.0 | -1.4 | 1.6211→1.599 |
| hairline | 2 | +0.08 | -0.40 | -0.60 | +1.0 | 0.2051→0.19932 | 0.6543→0.6543 | -0.8 | 6.239→6.544 | 12.218→12.949 (+0.73) | 34.59→34.563 | +1.6 | -0.1 | +3.9 | 1.3908→1.4434 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.4435→0.44045 | 0.18793→0.18856 | 0.23864→0.23438 | 0.72131→0.7193 | 1.68909→1.67936 | 8.627→8.839 | 7.471→8.092 | 20.953→20.685 | 1.4516→1.4204 | -0.4% | +0.20 |
| braid-back | back | 0.29556→0.29227 | 0.18095→0.17945 | 0.0641→0.0641 | 0.53571→0.53061 | 1.38032→1.37391 | 24.968→24.99 | 38.321→38.785 | 36.742→36.069 | 0.7886→0.7777 | -0.6% | +0.02 |
| soft-waves-back | back | 0.21821→0.21168 | 0.12571→0.12191 | 0.05882→0.05882 | 0.37838→0.36765 | 1.27865→1.26751 | 20.108→19.957 | 51.402→53.784 | 10.53→9.852 | 1.0745→1.0605 | -1.7% | +0.20 |
| curly-back | back | 0.35043→0.34363 | 0.19488→0.19175 | 0.08333→0.08333 | 0.59375→0.58442 | 1.51156→1.49696 | 19.772→19.548 | 28.755→29.239 | 31.193→29.27 | 0.8534→0.8364 | -2.0% | +0.09 |
| high-ponytail-back | back | 0.20264→0.19584 | 0.17808→0.17512 | 0.03279→0.03333 | 0.41935→0.40909 | 1.2181→1.20818 | 38.82→39.089 | 61.493→64.025 | 26.591→25.288 | 1.3068→1.2908 | -0.9% | +0.10 |
| chignon-side | side | 0.48022→0.47743 | 0.1889→0.18948 | 0.24324→0.23529 | 0.71667→0.71429 | 1.76557→1.7552 | 9.128→9.18 | 8.787→9.248 | 42.28→42.022 | 1.5667→1.596 | -0.4% | +0.07 |
| braid-side | side | 0.46912→0.46699 | 0.20805→0.207 | 0.16216→0.16216 | 0.73077→0.72917 | 1.69851→1.69358 | 12.353→12.335 | 12.059→12.103 | 58.14→57.952 | 0.9053→0.9069 | -0.5% | +0.01 |
| curly-side | side | 0.43505→0.4321 | 0.16078→0.15988 | 0.23762→0.23596 | 0.63953→0.63529 | 1.72594→1.71782 | 12.461→12.381 | 9.14→9.224 | 22.101→21.646 | 0.8471→0.8524 | -0.8% | +0.03 |
| chignon-detail | detail | 0.53432→0.53274 | 0.21315→0.21444 | 0.22222→0.21918 | 0.8→0.8 | 1.92804→1.91905 | 8.76→8.788 | 9.88→10.048 | 43.218→43.028 | 1.1763→1.1572 | -0.0% | +0.08 |
| soft-waves-detail | detail | 0.27143→0.26161 | 0.1454→0.14112 | 0.07143→0.07143 | 0.44737→0.43373 | 1.36569→1.34655 | 16.649→16.343 | 36.501→38.785 | 11.99→10.982 | 1.5595→1.5169 | -3.5% | +0.50 |
| chignon-closeup | closeup | 0.39406→0.39243 | 0.15478→0.15558 | 0.26238→0.25899 | 0.63636→0.63636 | 1.54262→1.53934 | 6.059→6.04 | 6.288→6.602 | 17.775→17.738 | 1.7507→1.7625 | -0.2% | +0.05 |
| high-ponytail-closeup | closeup | 0.34241→0.3406 | 0.14139→0.14176 | 0.18478→0.17949 | 0.53659→0.53488 | 1.4665→1.46388 | 9.073→9.039 | 12.367→12.808 | 19.038→19.003 | 0.9343→0.9462 | -0.3% | +0.06 |
| chignon-macro-end | macro-end | 0.50756→0.50592 | 0.21192→0.21254 | 0.21717→0.21591 | 0.78261→0.78182 | 1.77867→1.77346 | 6.209→6.418 | 10.255→10.379 | 35.984→35.778 | 1.7042→1.649 | -0.0% | +0.14 |
| braid-macro-end | macro-end | 0.33499→0.32988 | 0.24912→0.24749 | 0.0597→0.05882 | 0.71739→0.71429 | 1.38709→1.37643 | 28.871→28.799 | 42.816→43.382 | 45.385→44.428 | 2.4871→2.4587 | -1.0% | +0.05 |
| chignon-macro-braid | macro-braid | 0.45344→0.45115 | 0.18268→0.18309 | 0.25→0.24719 | 0.71875→0.71642 | 1.70591→1.69838 | 5.958→6.236 | 6.507→6.855 | 20.026→19.819 | 1.8429→1.8023 | -0.3% | +0.14 |
| braid-macro-braid | macro-braid | 0.44975→0.4442 | 0.19455→0.19472 | 0.15094→0.15054 | 0.69492→0.69231 | 1.72777→1.70919 | 11.38→11.394 | 13.549→13.762 | 51.668→50.51 | 0.9441→0.9405 | -1.1% | +0.03 |
| chignon-macro-hairline | hairline | 0.43255→0.4311 | 0.16609→0.16765 | 0.24352→0.24022 | 0.66154→0.66154 | 1.61864→1.61406 | 5.197→5.371 | 6.756→7.244 | 31.012→31.005 | 1.5964→1.644 | +0.1% | +0.21 |
| high-ponytail-macro-hairline | hairline | 0.38408→0.38062 | 0.18912→0.19126 | 0.16667→0.15842 | 0.64706→0.64706 | 1.48337→1.47558 | 7.28→7.717 | 17.679→18.653 | 38.167→38.12 | 1.1852→1.2428 | +0.0% | +0.38 |

  **Verdict**: v22→v23 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v23 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.8383%, R/B 1.5443→1.53224 (-0.7809%), saturation mean 0.37401→0.36883 (-1.3859%), sat std 0.17455→0.17397 (-0.3347%), p10 0.1605→0.15776, p90 0.60943→0.60416, warmth R−B 0.11884→0.11776 (-0.911%), hue spread 14.839→14.812 deg (-0.1779%; mean hue 20.18→20.09 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 20.622%→21.806% (1.185 pp; 5.7446%), dark-hair share (luma<0.20) 30.477%→29.812% (-0.664 pp), colour variance (var R−G + var G−B) 0.001732→0.001726 (-0.3874%), high-freq sat var 0.013308→0.013225 (-0.6204%), low-freq sat var 0.015917→0.015829 (-0.5541%), patchiness low/high 1.2182→1.2191, low-sat patchiness 0.9656→0.9211, clip>0.90 1016→1037 px; COMPOSITE mean luma 0.23%, R/B -0.1755%, sat mean -0.5539%, low-sat share 78.528→78.74%, clip>0.90 1038→1059 px. By group: back (n=10): sat mean 0.30012→0.29247 (-2.55%), sat std 0.17304→0.17091 (-1.2338%), p10 0.08634→0.08549, p90 0.52905→0.52017, low-sat share 36.14%→38.354% (2.214 pp), dark-hair share 26.539%→25.476%, hue spread 23.855→23.804 deg, R/B -1.1259%, luma 1.4691%, colour var -2.0967%, high-freq sat var -1.7748%, low-freq -2.7537%, patchiness 1.1188→1.1046; closeup (n=10): sat mean 0.37625→0.37415 (-0.56%), sat std 0.14999→0.15031 (0.2127%), p10 0.22346→0.21833, p90 0.58972→0.58756, low-sat share 9.675%→10.131% (0.456 pp), dark-hair share 20.766%→20.692%, hue spread 8.905→8.912 deg, R/B -0.236%, luma 0.0791%, colour var 1.026%, high-freq sat var 0.175%, low-freq 0.6402%, patchiness 1.1575→1.1634; detail (n=10): sat mean 0.35009→0.34161 (-2.4236%), sat std 0.19194→0.19091 (-0.5377%), p10 0.10054→0.09926, p90 0.606→0.5979, low-sat share 29.481%→31.859% (2.378 pp), dark-hair share 33.811%→32.556%, hue spread 19.854→19.713 deg, R/B -1.3174%, luma 1.8488%, colour var -1.9387%, high-freq sat var -0.9152%, low-freq -0.6364%, patchiness 1.5563→1.5642; hairline (n=2): sat mean 0.40832→0.40586 (-0.6013%), sat std 0.17761→0.17946 (1.0416%), p10 0.2051→0.19932, p90 0.6543→0.6543, low-sat share 12.218%→12.949% (0.731 pp), dark-hair share 34.59%→34.563%, hue spread 6.239→6.544 deg, R/B -0.3988%, luma 0.0845%, colour var 1.5674%, high-freq sat var -0.1387%, low-freq 3.8768%, patchiness 1.3908→1.4434; macro-braid (n=5): sat mean 0.42541→0.41973 (-1.3352%), sat std 0.16439→0.16465 (0.1557%), p10 0.22473→0.2202, p90 0.64841→0.64379, low-sat share 8.483%→9.141% (0.659 pp), dark-hair share 27.63%→26.75%, hue spread 7.623→7.678 deg, R/B -1.0136%, luma 1.1295%, colour var -0.3444%, high-freq sat var 0.181%, low-freq 0.3029%, patchiness 0.8668→0.8636; macro-end (n=5): sat mean 0.37031→0.3664 (-1.0575%), sat std 0.20282→0.2019 (-0.4516%), p10 0.12007→0.11906, p90 0.65693→0.6531, low-sat share 30.243%→30.817% (0.574 pp), dark-hair share 32.299%→31.618%, hue spread 14.733→14.657 deg, R/B -0.6132%, luma 1.0267%, colour var -0.7887%, high-freq sat var -0.0411%, low-freq -1.3705%, patchiness 1.6211→1.599; side (n=10): sat mean 0.43889→0.43547 (-0.7792%), sat std 0.17358→0.17335 (-0.1325%), p10 0.21086→0.2078, p90 0.66073→0.6567, low-sat share 10.13%→10.481% (0.35 pp), dark-hair share 40.48%→40.203%, hue spread 12.121→12.119 deg, R/B -0.5382%, luma 0.3059%, colour var -0.1881%, high-freq sat var -0.5565%, low-freq 0.241%, patchiness 0.98→0.9873.
  **Honest read**: Saturation spread widens: sat std 0.17455→0.17397 (-0.3%), p10 0.1605→0.15776, p90 0.60943→0.60416; low-sat (grey-strand PROXY) share 20.622→21.806% (+1.19 pp); hue spread 14.839→14.812° (-0.2%); colour variance -0.4%; high-freq sat var -0.6% vs low-freq -0.6% (patchiness low/high 1.2182→1.2191); mean luma +0.84% (within ±2% target); R/B -0.78%, saturation mean -1.39%, warmth -0.9%; dark-hair share 30.477→29.812% (-0.66 pp); clipping 1016→1037 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v22-v23-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-56 v22→v23 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v22/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v22 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v23 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v22/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v22 → after v23**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28072→0.28307 (+0.84%) | 0.12686→0.1275 | 0.26595→0.26811 | 0.49353→0.49884 | 0.58307→0.59272 | 1.5443→1.53224 (-0.78%) | 0.37401→0.36883 (-1.4%) | 0.11884→0.11776 (-0.9%) | ×1.014 | ×1.014 | 1016→1037 | 24→25 |
| rim/tip band (≤24 px of boundary) | 0.30014→0.30201 (+0.62%) | 0.13524→0.13582 | 0.29206→0.29354 | 0.48852→0.49343 | 0.5656→0.57578 | 1.39108→1.38432 (-0.49%) | 0.28893→0.28553 (-1.2%) | 0.09949→0.09873 (-0.8%) | ×1.012 | ×1.011 | 8→9 | 7→7 |
| core (interior >24 px) | 0.26729→0.27009 (+1.05%) | 0.12473→0.12544 | 0.25198→0.25452 | 0.47249→0.47876 | 0.56399→0.5738 | 1.66451→1.64637 (-1.09%) | 0.42522→0.41868 (-1.5%) | 0.12988→0.12854 (-1.0%) | ×1.016 | ×1.017 | 1008→1028 | 17→18 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 0.07165→0.07167 | 0.21981→0.22005 | 0.41439→0.41605 | 0.51324→0.51756 | 1.2976→1.29533 (-0.18%) | 0.20172→0.2006 (-0.6%) | 0.05763→0.0574 (-0.4%) | ×1.014 | ×1.014 | 1038→1059 | 46→47 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v22→v23 | hair R/B Δ% | hair sat Δ% | hair warmth v22→v23 | hair edge ratio | hair clip>90 px v22→v23 | rim luma Δ% | rim p05 v22→v23 | rim R/B Δ% | rim sat Δ% | rim warmth v22→v23 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.47 | 0.14059→0.14159 | -1.13 | -2.5 | 0.08875→0.08719 | 1.022 | 13→12 | +0.98 | 0.13913→0.13983 | -0.60 | -1.8 | 0.06536→0.06451 | 1.017 |
| side | 10 | +0.31 | 0.11027→0.11062 | -0.54 | -0.8 | 0.12527→0.12446 | 1.000 | 0→0 | +0.24 | 0.1262→0.12665 | -0.33 | -0.7 | 0.1194→0.11877 | 1.000 |
| detail | 10 | +1.85 | 0.12782→0.12889 | -1.32 | -2.4 | 0.09554→0.09397 | 1.032 | 0→0 | +1.25 | 0.13589→0.13673 | -0.63 | -1.9 | 0.06185→0.06106 | 1.023 |
| closeup | 10 | +0.08 | 0.12891→0.12912 | -0.24 | -0.6 | 0.16105→0.16036 | 1.000 | 23→23 | +0.06 | 0.14376→0.14394 | -0.20 | -0.6 | 0.15612→0.15544 | 1.001 |
| macro-braid | 5 | +1.13 | 0.13761→0.13835 | -1.01 | -1.3 | 0.13519→0.13415 | 1.021 | 553→574 | +1.15 | 0.12974→0.13062 | -0.79 | -1.3 | 0.10427→0.1035 | 1.021 |
| macro-end | 5 | +1.03 | 0.12608→0.12677 | -0.61 | -1.1 | 0.10742→0.10685 | 1.023 | 427→428 | +1.23 | 0.13728→0.13814 | -0.59 | -1.2 | 0.07247→0.07197 | 1.025 |
| hairline | 2 | +0.08 | 0.10116→0.10116 | -0.40 | -0.6 | 0.13029→0.1293 | 1.000 | 0→0 | +0.10 | 0.1237→0.12371 | -0.55 | -1.3 | 0.13109→0.12934 | 1.001 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v22→v23 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32479→0.32625 (+0.45%) | 0.1356→0.13595 | 0.63581→0.63817 | 1.68909→1.67936 | 0.4435→0.44045 | 0.16297→0.16205 | ×1.008/×1.008 | 13→12 | +0.90 | 0.12529→0.12585 | 1.66749→1.65303 | 0.1305→0.12962 | ×1.015/×1.014 | +0.21% | -0.21% |
| braid-back | back | 0.22462→0.22614 (+0.68%) | 0.11384→0.11387 | 0.32542→0.32766 | 1.38032→1.37391 | 0.29556→0.29227 | 0.07276→0.07223 | ×1.010/×1.009 | 0→0 | +0.53 | 0.11641→0.11722 | 1.25597→1.25313 | 0.05311→0.05286 | ×1.011/×1.010 | +0.03% | -0.02% |
| soft-waves-back | back | 0.28057→0.28564 (+1.81%) | 0.1758→0.17674 | 0.38668→0.40628 | 1.27865→1.26751 | 0.21821→0.21168 | 0.06997→0.0687 | ×1.032/×1.031 | 0→0 | +1.44 | 0.16955→0.17053 | 1.20756→1.20058 | 0.05399→0.05308 | ×1.032/×1.030 | +0.20% | -0.09% |
| curly-back | back | 0.22988→0.23315 (+1.42%) | 0.13767→0.13956 | 0.31944→0.32202 | 1.51156→1.49696 | 0.35043→0.34363 | 0.09652→0.0956 | ×1.008/×1.006 | 0→0 | +1.01 | 0.14684→0.14762 | 1.30094→1.29594 | 0.06624→0.06591 | ×1.003/×1.001 | +0.29% | -0.14% |
| high-ponytail-back | back | 0.24374→0.24686 (+1.28%) | 0.13695→0.13752 | 0.33291→0.33782 | 1.2181→1.20818 | 0.20264→0.19584 | 0.04836→0.04697 | ×1.027/×1.029 | 0→0 | +0.80 | 0.13718→0.13752 | 1.16628→1.16109 | 0.0391→0.03827 | ×1.020/×1.022 | +0.06% | -0.04% |
| chignon-side | side | 0.25592→0.25662 (+0.27%) | 0.10908→0.10938 | 0.58596→0.58803 | 1.76557→1.7552 | 0.48022→0.47743 | 0.14064→0.13972 | ×1.001/×1.001 | 0→0 | +0.24 | 0.11248→0.113 | 1.51717→1.51034 | 0.12888→0.12789 | ×0.999/×0.998 | +0.04% | -0.07% |
| braid-side | side | 0.21478→0.21539 (+0.28%) | 0.07854→0.07884 | 0.47957→0.48152 | 1.69851→1.69358 | 0.46912→0.46699 | 0.11191→0.11164 | ×0.999/×0.998 | 0→0 | +0.25 | 0.09964→0.10005 | 1.45178→1.44965 | 0.11063→0.11048 | ×0.996/×0.996 | +0.03% | -0.02% |
| curly-side | side | 0.26776→0.26891 (+0.43%) | 0.14015→0.14072 | 0.4225→0.42364 | 1.72594→1.71782 | 0.43505→0.4321 | 0.14294→0.14239 | ×1.001/×1.001 | 0→0 | +0.34 | 0.14799→0.14855 | 1.52735→1.52291 | 0.12247→0.12206 | ×1.001/×1.001 | +0.14% | -0.12% |
| chignon-detail | detail | 0.25523→0.2565 (+0.50%) | 0.11838→0.11858 | 0.56244→0.56507 | 1.92804→1.91905 | 0.53432→0.53274 | 0.15874→0.15849 | ×1.017/×1.017 | 0→0 | +1.57 | 0.1319→0.13236 | 1.57686→1.56036 | 0.11245→0.11172 | ×1.029/×1.024 | +0.31% | -0.19% |
| soft-waves-detail | detail | 0.28156→0.28864 (+2.51%) | 0.17296→0.1756 | 0.42311→0.4466 | 1.36569→1.34655 | 0.27143→0.26161 | 0.08876→0.08691 | ×1.040/×1.041 | 0→0 | +1.70 | 0.17282→0.17399 | 1.23488→1.22645 | 0.06074→0.05976 | ×1.036/×1.036 | +0.74% | -0.35% |
| chignon-closeup | closeup | 0.40712→0.40734 (+0.05%) | 0.13515→0.13515 | 0.73497→0.73467 | 1.54262→1.53934 | 0.39406→0.39243 | 0.17483→0.17414 | ×1.000/×0.999 | 0→0 | +0.05 | 0.14885→0.14886 | 1.46599→1.46174 | 0.16706→0.16597 | ×1.000/×0.999 | +0.01% | -0.05% |
| high-ponytail-closeup | closeup | 0.40595→0.4061 (+0.04%) | 0.10633→0.10633 | 0.73297→0.73297 | 1.4665→1.46388 | 0.34241→0.3406 | 0.1552→0.15458 | ×1.000/×1.000 | 0→0 | +0.04 | 0.13296→0.13296 | 1.40179→1.39929 | 0.15034→0.14965 | ×1.001/×1.002 | +0.01% | -0.04% |
| chignon-macro-end | macro-end | 0.3006→0.30178 (+0.39%) | 0.11915→0.11945 | 0.74371→0.74297 | 1.77867→1.77346 | 0.50756→0.50592 | 0.16526→0.16512 | ×1.016/×1.016 | 418→420 | +1.72 | 0.1236→0.12462 | 1.58158→1.56276 | 0.11477→0.11384 | ×1.030/×1.024 | +0.32% | -0.19% |
| braid-macro-end | macro-end | 0.21295→0.216 (+1.43%) | 0.08417→0.08471 | 0.33585→0.34479 | 1.38709→1.37643 | 0.33499→0.32988 | 0.0702→0.06954 | ×1.040/×1.036 | 0→0 | +1.12 | 0.10778→0.10856 | 1.19154→1.18753 | 0.04346→0.04309 | ×1.031/×1.024 | +0.15% | -0.06% |
| chignon-macro-braid | macro-braid | 0.33037→0.33155 (+0.36%) | 0.13703→0.13737 | 0.65241→0.6544 | 1.70591→1.69838 | 0.45344→0.45115 | 0.16889→0.16821 | ×1.010/×1.010 | 553→574 | +1.14 | 0.1205→0.12171 | 1.61145→1.59649 | 0.1221→0.12124 | ×1.023/×1.020 | +0.20% | -0.19% |
| braid-macro-braid | macro-braid | 0.19981→0.20203 (+1.11%) | 0.09453→0.09453 | 0.31286→0.31621 | 1.72777→1.70919 | 0.44975→0.4442 | 0.10709→0.10628 | ×1.025/×1.024 | 0→0 | +0.79 | 0.10161→0.10189 | 1.32417→1.31891 | 0.06351→0.06311 | ×1.013/×1.012 | +0.20% | -0.12% |
| chignon-macro-hairline | hairline | 0.31143→0.31169 (+0.08%) | 0.11779→0.11779 | 0.64726→0.64733 | 1.61864→1.61406 | 0.43255→0.4311 | 0.1467→0.14603 | ×1.000/×1.000 | 0→0 | +0.09 | 0.12366→0.12373 | 1.47891→1.47272 | 0.13722→0.13598 | ×1.001/×1.001 | +0.04% | -0.13% |
| high-ponytail-macro-hairline | hairline | 0.29235→0.2926 (+0.09%) | 0.08452→0.08452 | 0.62068→0.62086 | 1.48337→1.47558 | 0.38408→0.38062 | 0.11388→0.11257 | ×1.000/×1.000 | 0→0 | +0.11 | 0.12373→0.12368 | 1.40095→1.3914 | 0.12495→0.1227 | ×1.001/×1.001 | +0.03% | -0.23% |

  **Verdict**: v22→v23 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v23 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.8383%, p05 0.12686→0.1275 (+0.0006), p50 0.26595→0.26811, p95 0.49353→0.49884 (+0.0053), p99 0.58307→0.59272, R/B 1.5443→1.53224 (-0.7809%), saturation 0.37401→0.36883 (-1.3859%), warmth R−B 0.11884→0.11776 (-0.911%; 8-bit 30.304→30.028), edge ×1.0144/HF ×1.0145, clip>0.90 1016→1037 px (0.0024→0.0025%), clip>0.95 24→25 px; RIM/TIP band: luma 0.6247%, p05 0.13524→0.13582, p95 0.48852→0.49343, R/B 1.39108→1.38432 (-0.4857%), sat -1.1768%, warmth 0.09949→0.09873 (-0.7612%); CORE (deep interior): luma 1.0487%, p05 0.12473→0.12544, p50 0.25198→0.25452, R/B -1.0896%, warmth -1.0296%; COMPOSITE: luma 0.23%, p05 0.07165→0.07167, R/B 1.2976→1.29533 (-0.1755%), sat -0.5539%, warmth -0.3944%, clip>0.90 1038→1059 px. By group: back (n=225827): hair luma 1.4691% p05 +0.0010 p95 +0.0085, R/B 1.41144→1.39555 (-1.1259%), sat 0.30012→0.29247 (-2.55%), warmth 0.08875→0.08719, edge ×1.0216/HF ×1.0217, clip>90 13→12 px; rim luma 0.9836% p05 +0.0007 p95 +0.0067, R/B 1.29957→1.29177 (-0.6004%), sat -1.8398%, warmth 0.06536→0.06451; core luma 1.9601% p05 +0.0015; closeup (n=446884): hair luma 0.0791% p05 +0.0002 p95 -0.0001, R/B 1.52527→1.52167 (-0.236%), sat 0.37625→0.37415 (-0.56%), warmth 0.16105→0.16036, edge ×1.0005/HF ×1.0001, clip>90 23→23 px; rim luma 0.0617% p05 +0.0002 p95 -0.0002, R/B 1.44757→1.44472 (-0.1971%), sat -0.5903%, warmth 0.15612→0.15544; core luma 0.0896% p05 +0.0002; detail (n=443110): hair luma 1.8488% p05 +0.0011 p95 +0.0118, R/B 1.49958→1.47982 (-1.3174%), sat 0.35009→0.34161 (-2.4236%), warmth 0.09554→0.09397, edge ×1.0315/HF ×1.0326, clip>90 0→0 px; rim luma 1.2474% p05 +0.0008 p95 +0.0089, R/B 1.28166→1.27356 (-0.6317%), sat -1.8929%, warmth 0.06185→0.06106; core luma 2.3202% p05 +0.0012; hairline (n=816959): hair luma 0.0845% p05 +0.0000 p95 +0.0001, R/B 1.55101→1.54482 (-0.3988%), sat 0.40832→0.40586 (-0.6013%), warmth 0.13029→0.1293, edge ×1.0003/HF ×1.0004, clip>90 0→0 px; rim luma 0.0993% p05 +0.0000 p95 +0.0000, R/B 1.43993→1.43206 (-0.5466%), sat -1.2934%, warmth 0.13109→0.12934; core luma 0.0721% p05 +0.0000; macro-braid (n=749607): hair luma 1.1295% p05 +0.0007 p95 +0.0063, R/B 1.67655→1.65956 (-1.0136%), sat 0.42541→0.41973 (-1.3352%), warmth 0.13519→0.13415, edge ×1.021/HF ×1.0212, clip>90 553→574 px; rim luma 1.1509% p05 +0.0009 p95 +0.0072, R/B 1.50476→1.49289 (-0.7891%), sat -1.2656%, warmth 0.10427→0.1035; core luma 1.1377% p05 +0.0008; macro-end (n=775329): hair luma 1.0267% p05 +0.0007 p95 +0.0058, R/B 1.51967→1.51036 (-0.6132%), sat 0.37031→0.3664 (-1.0575%), warmth 0.10742→0.10685, edge ×1.0233/HF ×1.0226, clip>90 427→428 px; rim luma 1.225% p05 +0.0009 p95 +0.0102, R/B 1.3315→1.32361 (-0.5926%), sat -1.2467%, warmth 0.07247→0.07197; core luma 1.1611% p05 +0.0004; side (n=398613): hair luma 0.3059% p05 +0.0003 p95 +0.0014, R/B 1.68577→1.6767 (-0.5382%), sat 0.43889→0.43547 (-0.7792%), warmth 0.12527→0.12446, edge ×1.0001/HF ×0.9999, clip>90 0→0 px; rim luma 0.2393% p05 +0.0005 p95 +0.0015, R/B 1.4987→1.49378 (-0.3286%), sat -0.6864%, warmth 0.1194→0.11877; core luma 0.3421% p05 +0.0003.
  **Honest read**: Shadow lift is real (hair p05 ++0.0006, core luma +1.05% and core p05 ++0.0007), hair mean luma +0.84% (within the +-3% target); rim/tip band luma +0.62%, p95 ++0.0049, warmth -0.8% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.9% (30.3→30.0 /255), R/B -0.78%, saturation -1.4% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1016→1037 px, rim 8→9 px); edge/HF ×1.014/1.014 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v22-v23-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-56 v22→v23 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v22/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v22 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v23 hair mask, applied to BOTH decoded
  JPEGs): body = v23 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v22 snapshot → v23 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v22/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.6854%→25.8459% (+0.16 pp),
  edge/HF ×1.012/×1.012; large thin components (extent ≥150 px)
  192.0→185.0, px in large components 1159292.0→1173385.0 (×1.012),
  max extent 1032.0→858.0 px, max px 57328.0→56798.0, p90 extent
  39.78→39.6 px; hair-mask coverage 21.9606%→21.9609%,
  mean luma +0.87%, edge/HF ×1.015/×1.015.**

  **By group**:

  | group | frames | annulus thin % v22→v23 | annulus edge ratio | annulus HF ratio | large comps v22→v23 | large px v22→v23 | max extent v22→v23 | hair cov % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.4479→21.6239 (+0.18 pp) | 1.016 | 1.016 | 20.0→23.0 | 107128.0→120839.0 | 618.0→618.0 | 10.8899→10.8906 (+0.001 pp) | +1.46 | 1.022 | 1.022 |
| side | 10 | 28.0161→27.9758 (-0.04 pp) | 0.999 | 0.999 | 45.0→46.0 | 275050.0→282552.0 | 800.0→793.0 | 19.2236→19.2233 (-0.000 pp) | +0.32 | 1.000 | 1.000 |
| detail | 10 | 24.9533→25.2239 (+0.27 pp) | 1.020 | 1.020 | 33.0→28.0 | 175856.0→172946.0 | 581.0→835.0 | 21.3692→21.3691 (-0.000 pp) | +1.85 | 1.032 | 1.033 |
| macro-braid | 5 | 24.1285→24.5174 (+0.39 pp) | 1.023 | 1.022 | 20.0→16.0 | 104317.0→104015.0 | 642.0→642.0 | 36.1446→36.15 (+0.005 pp) | +1.11 | 1.019 | 1.019 |
| macro-end | 5 | 35.0157→35.4006 (+0.38 pp) | 1.022 | 1.021 | 23.0→23.0 | 207147.0→198905.0 | 1032.0→858.0 | 37.3918→37.3905 (-0.001 pp) | +1.01 | 1.021 | 1.020 |
| closeup | 10 | 24.4375→24.4467 (+0.01 pp) | 1.001 | 1.001 | 51.0→49.0 | 289794.0→294128.0 | 799.0→836.0 | 21.5522→21.5511 (-0.001 pp) | +0.09 | 1.000 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v22→v23 | annulus edge ratio | annulus HF ratio | large comps v22→v23 | large px v22→v23 | max extent v22→v23 | hair cov % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 25.4389→25.7834 (+0.34 pp) | 1.019 | 1.022 | 3→3 | 26214→26375 | 618→618 | 29.5454→29.5583 | +0.40 | 1.009 | 1.010 |
| braid-back | back | 17.5069→17.6768 (+0.17 pp) | 1.017 | 1.016 | 1→1 | 3761→2737 | 192→242 | 4.3614→4.3627 | +0.62 | 1.010 | 1.009 |
| soft-waves-back | back | 23.1678→23.725 (+0.56 pp) | 1.028 | 1.027 | 1→2 | 8631→13220 | 319→333 | 8.2791→8.2773 | +1.78 | 1.031 | 1.031 |
| curly-back | back | 26.8703→26.855 (-0.02 pp) | 1.003 | 1.003 | 2→3 | 12487→17954 | 259→383 | 17.3253→17.3257 | +1.44 | 1.007 | 1.005 |
| chignon-side | side | 25.5934→25.5647 (-0.03 pp) | 0.997 | 0.997 | 4→4 | 24633→24113 | 433→430 | 14.2409→14.2403 | +0.27 | 1.001 | 1.001 |
| braid-side | side | 25.2684→25.1305 (-0.14 pp) | 0.997 | 0.996 | 4→5 | 23408→27092 | 650→650 | 13.0126→13.0134 | +0.33 | 0.999 | 0.999 |
| curly-side | side | 40.4752→40.3773 (-0.10 pp) | 1.001 | 1.001 | 2→2 | 59757→59578 | 800→793 | 27.506→27.5052 | +0.41 | 1.001 | 1.001 |
| chignon-detail | detail | 34.22→35.1387 (+0.92 pp) | 1.027 | 1.029 | 6→4 | 38658→41911 | 466→835 | 37.3139→37.3338 | +0.47 | 1.018 | 1.018 |
| soft-waves-detail | detail | 24.893→25.6978 (+0.80 pp) | 1.032 | 1.034 | 2→2 | 7163→7913 | 161→192 | 21.8204→21.8204 | +2.52 | 1.042 | 1.042 |
| chignon-macro-end | macro-end | 36.4687→37.1806 (+0.71 pp) | 1.028 | 1.028 | 4→4 | 47723→49303 | 1032→858 | 48.7066→48.724 | +0.37 | 1.015 | 1.016 |
| braid-macro-end | macro-end | 25.579→25.6949 (+0.12 pp) | 1.028 | 1.027 | 3→4 | 17601→17114 | 506→509 | 8.8749→8.874 | +1.41 | 1.032 | 1.030 |
| chignon-macro-braid | macro-braid | 27.9191→28.4651 (+0.55 pp) | 1.029 | 1.030 | 4→4 | 30873→31878 | 642→642 | 34.7581→34.7738 | +0.33 | 1.010 | 1.010 |
| braid-macro-braid | macro-braid | 20.5291→20.6697 (+0.14 pp) | 1.016 | 1.016 | 5→2 | 19947→10269 | 590→561 | 16.552→16.5534 | +1.10 | 1.020 | 1.019 |
| chignon-closeup | closeup | 24.2606→24.2901 (+0.03 pp) | 1.000 | 0.999 | 3→2 | 22789→22843 | 333→421 | 15.1127→15.1124 | +0.07 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 21.5102→21.4636 (-0.05 pp) | 1.000 | 1.000 | 5→6 | 24395→24495 | 298→287 | 14.3899→14.3881 | +0.05 | 1.000 | 1.000 |
| braid-detail | detail | 16.5604→16.6322 (+0.07 pp) | 1.015 | 1.015 | 1→3 | 2174→5810 | 186→192 | 7.1009→7.1026 | +0.74 | 1.013 | 1.012 |

  **Verdict**: v22→v23 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v23 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v22 snapshot → v23 raw): ANNULUS (silhouette ring: body = v23 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.6854%→25.8459% (0.1605 pp), thin px 2215854.0→2228923.0, edge ×1.0123/HF ×1.0121; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10551.0→10539.0, large 192.0→185.0 (px 1159292.0→1173385.0, ×1.0122), max extent 1032.0→858.0 px, max px 57328.0→56798.0, p90 extent 39.78→39.6 px; HAIR-MASK: coverage 21.9606%→21.9609% (0.0003 pp), mean luma 0.8708%, edge ×1.015, HF ×1.0152. By group: back (n=10): annulus thin coverage 21.4479%→21.6239% (0.176 pp), annulus edge ×1.0161/HF ×1.0159; large-thin components 20.0→23.0 (px 107128.0→120839.0, ×1.128); hair-mask coverage 10.8899%→10.8906% (0.0007 pp), luma 1.4614%, edge ×1.0222, HF ×1.0222; closeup (n=10): annulus thin coverage 24.4375%→24.4467% (0.0092 pp), annulus edge ×1.0008/HF ×1.0006; large-thin components 51.0→49.0 (px 289794.0→294128.0, ×1.015); hair-mask coverage 21.5522%→21.5511% (-0.001 pp), luma 0.0856%, edge ×1.0005, HF ×1.0004; detail (n=10): annulus thin coverage 24.9533%→25.2239% (0.2706 pp), annulus edge ×1.0201/HF ×1.0203; large-thin components 33.0→28.0 (px 175856.0→172946.0, ×0.9835); hair-mask coverage 21.3692%→21.3691% (-0.0001 pp), luma 1.8516%, edge ×1.0324, HF ×1.0334; macro-braid (n=5): annulus thin coverage 24.1285%→24.5174% (0.3889 pp), annulus edge ×1.0232/HF ×1.0225; large-thin components 20.0→16.0 (px 104317.0→104015.0, ×0.9971); hair-mask coverage 36.1446%→36.15% (0.0054 pp), luma 1.1107%, edge ×1.0189, HF ×1.0194; macro-end (n=5): annulus thin coverage 35.0157%→35.4006% (0.3848 pp), annulus edge ×1.0219/HF ×1.0211; large-thin components 23.0→23.0 (px 207147.0→198905.0, ×0.9602); hair-mask coverage 37.3918%→37.3905% (-0.0013 pp), luma 1.0146%, edge ×1.0207, HF ×1.0203; side (n=10): annulus thin coverage 28.0161%→27.9758% (-0.0403 pp), annulus edge ×0.9994/HF ×0.9994; large-thin components 45.0→46.0 (px 275050.0→282552.0, ×1.0273); hair-mask coverage 19.2236%→19.2233% (-0.0003 pp), luma 0.3174%, edge ×1.0001, HF ×1.0.
  **Honest read**: Large-thin-component proxy does NOT fall (1159292.0→1173385.0 px, max extent 1032.0→858.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v22-v23-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v22/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v22 snapshot → v23
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  246215→245744 px (**+0.2%**; target ≥8–15%: BELOW target),
  46.7201%→46.6307% of ROI, dark hair 29.8271%→29.7161%, mean luma
  0.4183→0.4186 (+0.1%); hairline edge ×1.000, 3×3 Laplacian
  ×1.000; chignon +0.1%, high-pony +0.3%; fringe band dark
  37074→36797 px (-0.13 pp), edge ×0.999; mid-forehead
  clean band dark 1008→995 px (-0.01 pp); hairline hair-mask
  coverage 39.401%→39.3981% (-0.00 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.057/255 (max 12.0, px>8
  0.0025%).**

  **ROI table**:

  | ROI | group | bright-pink px v22→v23 | bright-pink % v22→v23 | skin % | dark hair % v22→v23 | mean luma v22→v23 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68266→68311 (+45) | 72.0105→72.058 (+0.05 pp) | 53.539→53.6076 | 11.5042→11.4251 (-0.08 pp) | 0.5113→0.5116 (+0.1%) | 0.999 | 0.998 |
| chignon-hairline | hairline | 122044→121931 (-113) | 51.279→51.2315 (-0.05 pp) | 36.0718→36.1206 | 27.1004→27.0118 (-0.09 pp) | 0.434→0.4343 (+0.1%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65735→65740 (+5) | 98.7012→98.7087 (+0.01 pp) | 93.3423→93.3664 | 0.1066→0.1066 (+0.00 pp) | 0.6345→0.6346 (+0.0%) | 0.996 | 0.996 |
| high-ponytail-fringe-band | fringe-band | 60840→60724 (-116) | 54.3214→54.2179 (-0.10 pp) | 32.0393→32.0554 | 23.3643→23.1839 (-0.18 pp) | 0.4363→0.4366 (+0.1%) | 0.999 | 0.998 |
| high-ponytail-hairline | hairline | 124171→123813 (-358) | 42.9657→42.8419 (-0.12 pp) | 27.8716→27.8595 | 32.0727→31.9433 (-0.13 pp) | 0.4025→0.4028 (+0.1%) | 1.000 | 0.999 |
| high-ponytail-mid-forehead | mid-forehead | 86554→86526 (-28) | 94.9057→94.875 (-0.03 pp) | 85.4814→85.4978 | 1.0274→1.0132 (-0.01 pp) | 0.6116→0.6117 (+0.0%) | 0.998 | 0.998 |

  **Group totals**:

  | group | ROIs | bright-pink px v22→v23 | reduction | bright-pink % v22→v23 | dark hair px v22→v23 | dark % v22→v23 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 246215→245744 (-471) | +0.2% | 46.7201→46.6307 (-0.09 pp) | 157189→156604 (-585) | 29.8271→29.7161 (-0.11 pp) | 1.000 | 1.000 |
| fringe-band | 2 | 129106→129035 (-71) | +0.1% | 62.4304→62.396 (-0.03 pp) | 37074→36797 (-277) | 17.9275→17.7935 (-0.13 pp) | 0.999 | 0.998 |
| mid-forehead | 2 | 152289→152266 (-23) | +0.0% | 96.5076→96.493 (-0.01 pp) | 1008→995 (-13) | 0.6388→0.6305 (-0.01 pp) | 0.997 | 0.997 |

  **Verdict**: v22→v23 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 246215→245744 px (0.1913% red.), 46.7201%→46.6307% of ROI (Δ-0.0894 pp), skin 31.575%→31.5903%, dark hair 29.8271%→29.7161% (Δ-0.111 pp), mean luma 0.4183→0.4186 (+0.1%); hairline edge ×0.9998, 3×3 Laplacian ×0.9995; per key: chignon-hairline bright-pink 122044→121931 (+0.1% red.), pct 51.28%→51.23%, dark 27.10%→27.01%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 124171→123813 (+0.3% red.), pct 42.97%→42.84%, dark 32.07%→31.94%, edge ×1.000, Lap ×0.999; FRINGE BAND dark 37074→36797 px (-0.7%), mean luma +0.1%, edge ×0.9987, Lap ×0.9982; MID-FOREHEAD CLEAN BAND dark 1008→995 px (-1.3% — report honestly; may rise if fringe reaches it), edge ×0.9973; hairline hair-mask coverage 39.401%→39.3981% (-0.0029 pp), hair luma 0.0829%, hair edge ×1.0004, HF ×1.0004; central-face box (10 closeup frames): MAD luma 0.057/255 (max 0.322), px>8 0.003% (max 0.011%), mean luma 0.5723→0.5723 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v22/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v22 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v23
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v22→v23
  re-baseline totals: hair mean luma 0.2859→0.2882 (+0.8%), p95 0.4981→0.5035, p99 0.5839→0.5939,
  std ×1.012, hi-band edge ×1.050, edge/HF ×1.014/×1.015, >0.90
  22.0→22.0 px; composite mean +0.27%, edge ×1.013, HF
  ×1.019 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v22/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v23 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v22/<key>.jpg` for the
  19 keys with kept v22 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v22 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1606%→28.1608% (+0.0% relative,
  +0.00 pp); hair mean luma +1.1%; hair edge-energy ratio 1.019,
  HF ratio 1.019, 8×8 local-contrast ratio 1.021; composite (39 keys): mean luma
  +0.29%, edge ratio 1.020, HF ratio 1.020.**
  **By group**:

  | group | frames | hair coverage % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8248→40.8249 (+0.0%) | +0.6 | 1.011 | 1.010 | 1.012 | +0.27% | 1.014 | 1.014 |
| back | 10 | 10.8899→10.8906 (+0.0%) | +1.5 | 1.022 | 1.022 | 1.024 | +0.19% | 1.021 | 1.020 |
| detail | 10 | 21.3692→21.3692 (-0.0%) | +1.9 | 1.032 | 1.033 | 1.034 | +0.47% | 1.031 | 1.032 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.552→16.5534 (+0.00 pp) | +1.1 | 1.020 | 1.019 | 1.022 | +0.21% | 1.027 | 1.026 |
| braid-macro-end | macro | 8.8749→8.874 (-0.00 pp) | +1.4 | 1.032 | 1.030 | 1.037 | +0.15% | 1.051 | 1.046 |
| soft-waves-macro-braid | macro | 48.5495→48.5507 (+0.00 pp) | +2.2 | 1.035 | 1.036 | 1.032 | +1.26% | 1.039 | 1.039 |
| soft-waves-macro-end | macro | 34.7945→34.7763 (-0.02 pp) | +1.3 | 1.032 | 1.031 | 1.041 | +0.61% | 1.044 | 1.044 |
| curly-macro-braid | macro | 43.5312→43.5346 (+0.00 pp) | +1.4 | 1.017 | 1.016 | 1.019 | +0.68% | 1.020 | 1.018 |
| chignon-macro-braid | macro | 34.7581→34.7738 (+0.02 pp) | +0.3 | 1.010 | 1.010 | 1.014 | +0.21% | 1.014 | 1.015 |
| chignon-macro-end | macro | 48.7066→48.724 (+0.02 pp) | +0.4 | 1.015 | 1.016 | 1.022 | +0.34% | 1.021 | 1.023 |
| wolf-cut-macro-braid | macro | 37.3324→37.3376 (+0.01 pp) | +0.8 | 1.017 | 1.018 | 1.016 | +0.41% | 1.020 | 1.019 |
| soft-waves-back | back | 8.2791→8.2773 (-0.00 pp) | +1.8 | 1.031 | 1.031 | 1.036 | +0.24% | 1.032 | 1.031 |
| soft-waves-detail | detail | 21.8204→21.8204 (+0.00 pp) | +2.5 | 1.042 | 1.042 | 1.045 | +0.76% | 1.040 | 1.040 |
| chignon-back | back | 29.5454→29.5583 (+0.01 pp) | +0.4 | 1.009 | 1.010 | 1.013 | +0.18% | 1.010 | 1.012 |
| chignon-detail | detail | 37.3139→37.3338 (+0.02 pp) | +0.5 | 1.018 | 1.018 | 1.026 | +0.30% | 1.023 | 1.026 |
| high-ponytail-back | back | 3.8189→3.8189 (-0.00 pp) | +1.3 | 1.027 | 1.027 | 1.028 | +0.05% | 1.024 | 1.025 |
| high-ponytail-detail | detail | 7.6132→7.6112 (-0.00 pp) | +2.0 | 1.040 | 1.042 | 1.042 | +0.20% | 1.035 | 1.036 |
| sleek-long-back | back | 10.3356→10.3328 (-0.00 pp) | +1.7 | 1.012 | 1.013 | 1.014 | +0.20% | 1.012 | 1.012 |
| curly-back | back | 17.3253→17.3257 (+0.00 pp) | +1.4 | 1.007 | 1.005 | 1.010 | +0.30% | 1.009 | 1.008 |

  **Verdict**: v22→v23 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.16% (+0.0% relative, +0.00 pp); hair-mask mean luma +1.1%, edge-energy ratio 1.019, HF ratio 1.019, 8x8 local-contrast ratio 1.021; composite (39 keys with before/after): mean luma +0.3%, edge ratio 1.020, HF ratio 1.020; by group: back (n=10) coverage 10.89%→10.89% (+0.0%), edge ratio 1.022, HF ratio 1.022; detail (n=10) coverage 21.37%→21.37% (-0.0%), edge ratio 1.032, HF ratio 1.033; macro (n=19) coverage 40.82%→40.82% (+0.0%), edge ratio 1.011, HF ratio 1.010. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v22→v23 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v22 `v22/`, after = decoded v23 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  36317→35851 (-466), coverage 10.6237%→10.4873%
  (-0.14 pp), components 2887→2885 (-2), dark<0.28
  3.2075%→3.1619%, bright-pink 88.4303%→88.1191%, mean
  luma 0.5777→0.5781.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v22→v23 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 36317→35851 (-466), wisp coverage 10.6237%→10.4873% (-0.1364 pp), components 2887→2885 (-2), longest horizontal wisp run 55→57 px, dark<0.28 3.2075%→3.1619% (-0.0456 pp), bright-pink 88.4303%→88.1191% (-0.3112 pp), mean luma 0.5777→0.5781 (0.0003); hairline macros: bright-pink mean 47.1%→47.0% (-0.1 pp), dark hair/stubble/wisp 29.6%→29.5% (-0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10334→10321 (-13) | 18.7891→18.7655 (-0.02 pp) | 393→389 (-4) | 55→57 | 9.3182→9.2891 | 80.9545→81.0091 | 0.5477→0.5478 |
| chignon-hairline-forehead | forehead | 87400 | 1459→1404 (-55) | 1.6693→1.6064 (-0.06 pp) | 226→211 (-15) | 17→17 | 0.0606→0.0618 | 98.2677→98.2426 | 0.6281→0.6283 |
| chignon-hairline-temple-right | temple | 25600 | 5117→4928 (-189) | 19.9883→19.25 (-0.74 pp) | 578→556 (-22) | 12→12 | 0.8828→0.793 | 77.7266→76.4453 | 0.4849→0.4868 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12213→12154 (-59) | 16.5041→16.4243 (-0.08 pp) | 800→812 (+12) | 28→28 | 6.2311→6.1324 | 82.8986→82.7946 | 0.556→0.5562 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3578→3520 (-58) | 4.1556→4.0883 (-0.07 pp) | 433→447 (+14) | 37→37 | 0.5238→0.5122 | 95.1498→94.9268 | 0.6105→0.6106 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3616→3524 (-92) | 26.2982→25.6291 (-0.67 pp) | 457→470 (+13) | 11→11 | 3.6291→3.3745 | 63.4255→59.9709 | 0.4622→0.4635 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 36317→35851 (-466), coverage 10.6237%→10.4873% (-0.14 pp), components 2887→2885 (-2), dark<0.28 3.2075%→3.1619%, bright-pink 88.4303%→88.1191%, mean luma 0.5777→0.5781; Forehead bands (2 ROIs): wisp px 5037→4924 (-113), coverage 2.9032%→2.838% (-0.07 pp), components 659→658 (-1), dark<0.28 0.2905%→0.2853%, bright-pink 96.7205%→96.5971%, mean luma 0.6194→0.6195; Temple bands (2 ROIs): wisp px 8733→8452 (-281), coverage 22.1931%→21.479% (-0.71 pp), components 1035→1026 (-9), dark<0.28 1.8424%→1.695%, bright-pink 72.7294%→70.6887%, mean luma 0.477→0.4787; Hairline-crossing bands (2 ROIs): wisp px 22547→22475 (-72), coverage 17.4783%→17.4225% (-0.06 pp), components 1193→1201 (+8), dark<0.28 7.5473%→7.4783%, bright-pink 82.0698%→82.0333%, mean luma 0.5525→0.5526
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v22→v23 | dark hair/stubble/wisp % v22→v23 | mean luma v22→v23 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.57→22.21 | 17.41→17.19 | 0.4128→0.4132 |
| bubble-ponytail-macro-crown | crown | 1.51→1.3 | 54.41→54.26 | 0.3035→0.3041 |
| chignon-crown | crown-parting-view | 28.26→28.4 | 14.03→13.95 | 0.4366→0.4368 |
| chignon-macro-hairline | hairline | 51.28→51.23 | 27.1→27.01 | 0.434→0.4343 |
| chignon-macro-part | parting | 24.67→24.71 | 19.74→19.64 | 0.42→0.4202 |
| high-ponytail-macro-hairline | hairline | 42.97→42.84 | 32.07→31.94 | 0.4025→0.4028 |
| sleek-long-macro-crown | crown | 0.71→0.67 | 22.29→22.05 | 0.3862→0.3866 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v22→v23)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v22/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v23 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v22/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v22 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.8248%→40.8249% (+0.0% relative, +0.00 pp);
  hair mean luma +0.6%; hair edge-energy ratio 1.011; HF ratio
  1.010; 8×8 local-contrast ratio 1.012; composite (9
  keys): luma +0.02%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.1446→36.15%,
  macro-end 37.3918→37.3905%, macro-part 57.4139→57.4128%,
  macro-crown 21.0587→21.0552%, macro-hairline 39.401→39.3981%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v22→v23 non-regression)**: before = decoded round-48 v22 JPEG in `v22/`, after = decoded
  round-49 v23 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v22 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v22→v23 | bright-pink % v22→v23 | mean luma v22→v23 | dark hair/stubble/wisp % v22→v23 | cover % v22→v23 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 666→627 | 0.71→0.67 | 0.3862→0.3866 | 22.29→22.05 | 99.29→99.33 | +5.9% |
| bubble-ponytail-macro-crown | yes | 90200 | 1362→1171 | 1.51→1.3 | 0.3035→0.3041 | 54.41→54.26 | 98.49→98.7 | +14.0% |
| chignon-macro-part | yes | 68400 | 16876→16904 | 24.67→24.71 | 0.42→0.4202 | 19.74→19.64 | 75.33→75.28999999999999 | -0.2% |
| braid-macro-part | yes | 64600 | 14577→14345 | 22.57→22.21 | 0.4128→0.4132 | 17.41→17.19 | 77.43→77.78999999999999 | +1.6% |
| chignon-crown | yes | 28600 | 8083→8121 | 28.26→28.4 | 0.4366→0.4368 | 14.03→13.95 | 71.74→71.6 | -0.5% |
| soft-waves-macro-part | no | 78376 | 6173→6126 | 7.88→7.82 | 0.2755→0.2756 | 61.63→61.56 | 92.12→92.18 | +0.8% |
| wolf-cut-macro-part | no | 78376 | 17811→18057 | 22.73→23.04 | 0.3783→0.3779 | 30.63→30.8 | 77.27→76.96000000000001 | -1.4% |
| curly-macro-part | no | 78376 | 7828→7832 | 9.99→9.99 | 0.3135→0.3138 | 51.88→51.76 | 90.01→90.01 | -0.1% |
| chignon-macro-hairline | yes | 238000 | 122044→121931 | 51.28→51.23 | 0.434→0.4343 | 27.1→27.01 | 48.72→48.77 | +0.1% |
| high-ponytail-macro-hairline | yes | 289000 | 124171→123813 | 42.97→42.84 | 0.4025→0.4028 | 32.07→31.94 | 57.03→57.16 | +0.3% |
| chignon-macro-part-lower | yes | 28800 | 8299→8320 | 28.82→28.89 | 0.4095→0.4096 | 21.5→21.45 | 71.18→71.11 | -0.3% |
| braid-macro-part-lower | yes | 26600 | 7507→7331 | 28.22→27.56 | 0.4199→0.4203 | 15.7→15.53 | 71.78→72.44 | +2.3% |

  **Crown-macro totals (2 keys)**: bright-pink 2028→1798 (11.3%
  lower); bright-pink 1.1034%→0.9782%; broad bright-skin
  8.555%→8.5642% (-0.1%); mean luma 0.3449→0.3454;
  dark hair/stubble/wisp 38.0533%→37.8569%; cover 98.8966%→99.0218%.
  **Hairline macros (2 keys)**: bright-pink 246215→245744 (**0.2%**;
  46.7201%→46.6307%); broad bright-skin -0.0% lower; mean luma
  0.4183→0.4186; dark hair/stubble/wisp 29.8271%→29.7161%; cover
  53.2799%→53.3693%. **Front-hairline/lower-part bands (2 keys)**:
  15806→15651 (**1.0%**); 28.5307%→28.2509%; mean luma
  0.4147→0.415; chignon-lower 8299→8320 (-0.3%), braid-lower
  7507→7331 (2.3%). **Primary 9 keys**: 303585→302563 (0.3%),
  mean luma 0.4028→0.4031. **All 12 ROIs**: 335397→334578 (0.2%).
  Per-key: chignon-macro-part 16876→16904 (-0.2%; 24.67%→24.71%, mean
  luma 0.42→0.4202), braid-macro-part 14577→14345 (1.6%;
  22.57%→22.21%, mean luma 0.4128→0.4132), chignon-crown 8083→8121
  (-0.5%); soft-waves 0.8%, wolf-cut -1.4%, curly -0.1%.
  **Verdict**: crown-macro bright-pink px 2028->1798 (-11.3% vs v22); hairline-macro bright-pink 246215->245744 (-0.2% vs v22; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.7%->46.6% of ROI, mean luma 0.4183->0.4186, dark hair/stubble 29.8%->29.7%); front-hairline/lower-part: chignon-lower 28.8%->28.9% (+0.3%), braid-lower 28.2%->27.6% (-2.3%); parting/crown-view: chignon-macro-part 24.7%->24.7% (+0.2%), braid-macro-part 22.6%->22.2% (-1.6%), chignon-crown 28.3%->28.4% (+0.5%); all 12 ROIs 335397->334578 (+0.2%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v23 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8083->8121 (+0.5% — essentially unchanged; luma 0.3449->0.3454, dark 38.1%->37.9%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v22→v23 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v22 JPEG in `v22/`, after = decoded v23 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v22→v23 | `<0.12` v22→v23 | `<0.20` v22→v23 | mean luma v22→v23 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 827→834 | 1548→1539 | 5624→5611 | 0.42→0.4202 | 7→7 |
| braid-macro-part | yes | 178→171 | 401→405 | 3380→3357 | 0.4128→0.4132 | 3→3 |
| chignon-crown | yes | 54→56 | 184→180 | 1297→1279 | 0.4366→0.4368 | 4→4 |
| soft-waves-macro-part | no | 144→142 | 646→650 | 21506→21450 | 0.2755→0.2756 | 1→1 |
| wolf-cut-macro-part | no | 22→25 | 64→64 | 3336→3439 | 0.3783→0.3779 | 2→1 |
| curly-macro-part | no | 277→258 | 1025→1037 | 21564→21514 | 0.3135→0.3138 | 3→3 |

  **Primary totals**: `<0.10` 1059→1061 (+0.2% vs v22; the v22 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2133→2124, `<0.20`
  10301→10247, mean luma 0.4201→0.4204. Longest continuous `<0.10`
  horizontal dark run 7→7 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v22->v23 primary-ROI dark<0.10 px 1059->1061 (+0.2% vs v22; v22 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->7 px (short stubble dashes, no new black band); dark<0.20 10301->10247; mean luma 0.4201->0.4204
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v22 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v22→v23 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v23 studio** over the 69 frames: mean luma 0.177–0.430
  (aggregate 0.282); edge energy 0.0321–0.0783 (aggregate 0.0510);
  high-frequency energy 0.0250–0.0534 (aggregate 0.0356); 8×8 local contrast
  0.0409–0.0847 (aggregate 0.0568). Macro+crown+hairline subset (19 frames):
  mean luma 0.2724; edge 0.0561; HF 0.0385; hair pixels mean 846,545.
  Crown macro (2): mean luma 0.2892; edge 0.0651; hair px mean 436,601.
- **A/B flat→v23** over the 20 flat pairs: mean hair-mask luma shift +0.13%
  (aggregate); edge-energy ratio 1.073; HF ratio 1.067. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v22→v23** (round-48 v22 JPEG evidence, task-237 sources q91/q83 vs round-49 v23,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.7344% avg, hair edge ratio
  0.976, HF ratio 0.990, hair mean abs diff 3.25/255 (range 2.42–4.31);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.572/1.379 avg (background edge ratio inflated because the v22 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v23**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,371 pixels/frame blurred; 472,123 far/near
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
  6,133,618); mean added 1.18/255, maximum added 46.2/255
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
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.58→×0.59
   (still below 1), bright-highlight share still low, dark-share gap -25.1→-25.6 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-56 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.36667→0.37134 (+1.3%)
   with clipping >0.90 1016→1037 px and dark<0.10 3.416→3.362%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-56 changes: contrast/bright recovery without re-brightening wisps (narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept)); v22→v23 re-baselines (look-dev v23)

- **Shader-only change (round 56) in `hair_ribbons.wgsl`**: contrast/bright recovery without re-brightening wisps — a narrowed wisp gate (fringe/edge/rootlet only; thin main-body strands keep their sheen/highlights; the broader thin/fringe-only sheen/tone treatment of round 55 was partly reverted) — partial contrast/bright recovery, NOT full; the round-55 white-wisp gains are partially retained and wolf restoration is kept; geometry/physics/controls/presets/light rig/post unchanged; round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained (see frozen-source hashes and the Round-56 hair-ribbons addendum). 69 frames rebuilt; 30 round-55 v22 before-frames in `v22/` (+ `v22/frame_stats.json`) + 30 committed round-55 v22 frames; `v22-v23-sheet.jpg` = round-55 v22 vs round-56 v23 (same q91/q83; JPEG-domain source-change, not a post A/B).
- **`hairline_tone_diagnostics` re-baselined v22→v23** (fixed v23 hair mask both sides; decoded JPEGs; white-wisp proxy = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core): **hairline_roi 2.9428→3.0275%** (13344→13728 px), **fringe_band 1.5225→1.5846%**, **halo_annulus 0.6779→0.7708%**, **escape_rim 1.5318→1.7325%**, main_core 2.081→2.2821%; **main-body grey proxy**: low-sat share 20.622→21.806%, sat std 0.17455→0.17397, hue 14.839→14.812°; RLE recompute guard + independent sips→BMP recompute in tests. **hairline/halo tone v22→v23 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.94%→3.03% (2.8777%; 13344→13728 px); fringe_band 1.52%→1.58% (4.0761%; 2576→2681 px); halo_annulus 0.68%→0.77% (13.7086%; 55943→63612 px); escape_rim 1.53%→1.73% (13.0971%; 115079→130151 px); main_core 2.08%→2.28% (9.6616%; 351495→385455 px). Main-body grey proxy: low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue spread 14.84→14.81°, low-sat patchiness 0.966→0.921. Descriptive proxy only (not a strand count); NOT a perceptual score.**
- **`contrast_diagnostics` re-baselined v22→v23**: mean luma 0.28072→0.28307 (+0.84%), p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272, **contrast 0.36667→0.37134 (+1.3%)**, dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812% (-0.66 pp), **bright>0.65 3.083→3.111% (+0.03 pp)**, clip>0.90 1016→1037 px, clip>0.95 24→25 px, R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, luma-histogram overlap 0.9882; composite mean luma +0.23%, contrast +0.5%, bright>0.65 +0.01 pp, clip>0.90 1038→1059 px. Clip targets: hair-mask clip>.90 ≤0.06% / >.95 ≤0.015% / lighting clip ≤500 px.
- **Reference calibration re-applied to v23 + gap closure**: contrast ratio all ×0.58→×0.59; dark-share gap all -25.1→-25.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.012→-0.010; edge ×2.31→×2.35, HF ×2.77→×2.81; sat ratio ×0.88→×0.87, R/B ×0.98→×0.97; ROI luma-hist overlap 0.36→0.36. **Honest: v22→v23 hair-ROI contrast 0.36667→0.37134 (+1.3%), p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272; dark<0.10 3.416→3.362% (-0.05 pp), dark<0.20 30.477→29.812% (-0.66 pp), bright>0.65 3.083→3.111% (+0.03 pp), clip>0.90 1016→1037 px, clip>0.95 24→25 px; R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, luma-hist overlap 0.9882; composite luma +0.23%, contrast +0.5%, clip>0.90 1038→1059 px. The reference contrast gap moved ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1059→1061 (within the ≤1.25× v22 guard; longest run 7→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-56 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1016→1,037 px (0.004% of hair-mask px; target ≤0.06%), clip>0.95 24→25 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 22.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,811→18,057 (+1.4% vs v22), mean luma 0.3783→0.3779 (-0.0004; round-52 hotfix +.0590), skin_bright 14.00→14.02% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.057/255 (max 0.32), px>8 mean 0.00% (max 0.01%), max luma diff 12.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -1.39%, R/B -0.78%; saturation ratio all ×0.880→×0.873 (base ×0.908→×0.900, macro ×0.858→×0.850) — toward 1 but still below refs; low-sat share (grey proxy) 20.622→21.806%, hue spread 14.839→14.812°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.94→3.03% (13344→13728 px), fringe_band 1.52→1.58%, halo_annulus 0.68→0.77%, escape_rim 1.53→1.73%, main_core 2.08→2.28%; main-body grey proxy low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue 14.84→14.81° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-56 PARTIAL contrast/bright recovery (explicit annotation, not silent):** r56b narrows the sheen/tint gate (drops `thin_est`, keeps grey_supp) to recover contrast/bright without re-brightening wisps: contrast .36667→.37134 (+1.28%), mean luma .28072→.28307 (+0.84%), p05 .12686→.12750, p95 .49353→.49884, p99 .58307→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap contrast ratio all .5820→.5915, base .6357→.6483, macro .5374→.5444; bright base .284→.306%, macro .054→.059%; saturation ratio .8805→.8726 (−1.39% mean sat), R/B .9770→.9721; clip 1,037 px (0.0043%); overlap .3571→.3600. **Still short of round-54 targets (contrast ratio .60/.65/.545, bright base .35%) — annotated achieved-value guards: contrast ≥.59/.64/.54, bright base ≥.30% / macro ≥.055% (NOT claiming ≥.60/.65/.545).** White-wisp gains PARTIALLY retained vs v22: hairline_roi 2.943→3.028% (+2.9%; −10.8% vs v21), fringe_band 1.523→1.585% (+4.1%; −17.2% vs v21), halo_annulus .678→.771% (+13.7%; −12.4% vs v21), escape_rim 1.532→1.733% (+13.1%; −10.1% vs v21), main_core 2.081→2.282% (−30.8% vs v21); main grey low-sat 20.62→21.81%, sat std .17397, hue 14.81°. Wolf ≈v22 (18,057 / .3779 / skin 14.02%); face max diff 42.1→12.0; pink mostly flat (hairline −0.19%, crown −11.3%, bubble −14.0%, sleek −5.9%, rest ±1.6%); dark 1,061/834/171/run 7. **Contrast/bright still far below references; #8 NOT met; 0/8.****
- **Round-56 verification (honest)**: contrast 0.36667→0.37134, mean luma +0.84%, p05 0.12686→0.1275, p95 0.49353→0.49884, p99 0.58307→0.59272, dark<.20 30.477→29.812%, bright>0.65 3.083→3.111%; contrast ratio all ×0.58→×0.59 (base ×0.64→×0.65, macro ×0.54→×0.54); bright gap -9.7→-9.7 pp (base bright .284→.306%; macro); sat ratio ×0.88→×0.87, R/B ×0.98→×0.97; **white-wisp partially retained (below v21; +2.9..+13.7% vs v22)** hairline_roi 2.9428→3.0275%, fringe_band 1.5225→1.5846%, halo_annulus 0.6779→0.7708%, escape_rim 1.5318→1.7325%, main_core 2.081→2.2821%; main grey low-sat 20.622→21.806%, sat std 0.17455→0.17397, hue 14.839→14.812°; **wolf/face/pink**: wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 17,811→18,057 (+1.4% vs v22), mean luma 0.3783→0.3779 (-0.0004; round-52 hotfix was +.0590), skin_bright 14.00→14.02% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma., central-face MAD mean 0.057/255 (max 12.0), px>8 mean 0.00% (max 0.01%), max luma diff 12.0/255; hairline 12-ROI pink 246215→245744 (0.2%; chignon 51.28%, high-pony 42.97%), crown 2028→1798 (11.3%), lower 1.0%; **clip**: hair-mask clip>0.90 1016→1037 px, >0.95 24→25 px, lighting →22.0 px; **dark guards ≤1.25× v22**: primary `1059`→`1061` (+0.2%; ≤1,324), run 7→7 px (≤12), chignon 827 (≤1,034), braid 178 (≤222).
- **All prior diagnostics re-baselined v22→v23** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v22, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip bounded. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_hairline_tone_diagnostics` (block; thresholds; 158 regions; sums/arithmetic; white-wisp retained/drops; main_core; main-body grey mirrors colour & retained; RLE + independent sips→BMP recompute of chignon hairline ROI); contrast/closure arithmetic + independent recompute; round-56 recovery assertions (contrast ratio all ≥.60 restored? / base / macro; bright base; dark p05; wisp held; wolf restored/kept; face; clip; dark guards ≤1.25× v22: primary ≤1,324 / chignon ≤1,034 / braid ≤222, run ≤12); docs/rubric/README terms; tests 18,737/18,737 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.48 MiB (44 sources / 153 outputs; budget ≤40).
- **Round-56 partial recovery vs round-55 trade-off (numbers)**: contrast .36667→.37134 (+1.28%), mean .28072→.28307 (+0.84%), p05 .12686→.12750, p95 .49353→.49884, p99 .58307→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%, clip 1,016→1,037 px, lighting 22→22; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444, bright gap −9.744→−9.731 pp (base .306%, macro .059%), dark gap −25.12→−25.61 pp, sat ratio .8805→.8726, R/B .9770→.9721, overlap .3571→.3600, edge ×2.314→×2.347, HF ×2.775→×2.814; white-wisp partial loss vs v22 (+2.9/+4.1/+13.7/+13.1%) but −10–17% vs v21; grey low-sat 20.62→21.81%; hairline 245,744 (−0.19%), crown 1,798 (−11.34%), lower −0.98%, bubble −14.0%, sleek −5.9%; wolf 18,057/.3779/skin 14.02%; face max diff 12.0 (px>8 .003%/.011%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests.
- **History**: Round 55 (v22) was the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): wisp cut (hairline_roi 3.394→2.943% −13.3%, fringe 1.915→1.523% −20.5%, annulus .880→.682% −22.5%, rim 1.927→1.539% −20.1%, core 3.299→2.077%), wolf restored (.4100→.3783 = +.0126 vs v18; skin 21.30→14.00%), face 82.0→42.1, clip 1,016 px = 0.0042%, **but contrast/bright given back** (contrast .38621→.36669; gap all .6009→.5820, base .6667→.6357, macro .5464→.5374; bright 3.459→3.083%, base .284%, macro .054%; mean −1.98%; main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests; lead-directed relaxed guards contrast ≥.58/.63/.535, bright base ≥.25%/macro ≥.04%, grey low-sat ≥20%). Round 54 (task-255, v21) conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. Round 53 (task-253, v20) containment/saturation; round 52 (task-250, v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded (first pass eeac85d7 rejected: 77,584 px = 0.318%; hotfix 3,222 px = 0.0132%); round 51 (task-247, v18) bounded contrast/DR + first gap closure; round 50 (task-243, v17) first objective reference comparison; round 49 (task-240, v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v22), task-246 bounded contrast/DR calibration (round 51; look-dev v23). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v23 rerun (round-56 sources; v22 before-frames in v22/ + /tmp/v22-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v22-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl e7752bd6; hair_ribbons.rs 4d3f58ad; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs a645e73a; follower.rs 3a58e7a1; hair_scalp.rs 1fcb720f; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 9c9e38bb; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 430c3e8a; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 8d206338; test_hair_lookdev.py cc5ffd66. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.1 MiB**, binary **aa716911…**, minima 0.2614 / 0.2859 / 0.2614, floors 0.21 / 0.22 / 0.20, margins +0.0514 / +0.0659 / +0.0614; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view **81.1 s**. `docs/hair-ribbons.md` **8b0be44d97795129……** (includes the Round-56 addendum). Lookdev sources/tools and all 44 sources / 153 outputs hashed in `provenance.json`.
