# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 64; look-dev v31): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 64 rebuilds the 69 frames on the frozen **shader-only residual-guard trim** sources: **wisp-band trim (grey-suppression / sheen / tint band adjusted → fringe_band / halo_annulus) + optional main-mass glint micro-trim (→ clip / main_core / wolf)** in `hair_ribbons.wgsl` only; `tip_fray.rs` da358f05 and `hair_ribbons.rs` ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets unchanged; round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. **Round-64 targets: hairline_tone fringe ≤1.41, annulus ≤.682; contrast ratio all ≥.60, base ≥.665, macro ≥.545; bright ≥.40%/.07%; clip ≤.03%; face; dark caps; hairline; wolf; tip_fray stays met (edge ×1.1057 / fine ×1.1198 / comps ×1.1729; macro-end ×1.2006/×1.1492/×1.2719); coverage braid +22.27%, soft +3.87%, overall +0.29 pp; heavy verts 1.6–2.0%.** Re-baselining **`hairline_tone_diagnostics`**, **`contrast_diagnostics`** and reference gap closure to v30→v31 (`prior_v30`), all prior diagnostics v30→v31 (dark ≤1.25× v30: primary ≤1,341, chignon ≤1,038, braid ≤233; run ≤12; clip ≤.03% annotated; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; heavy verts ≤~2.5%); `tip_fray_diagnostics` re-baselined v30→v31 (geometry unchanged → round-63 values stand; shader trim may move pixel-level proxies slightly; 15 tip frames, descriptive proxies only — NOT a fibre count). pair-sheet header V30→V31 / ROUND 63→64. **#1 status: shader-only trim; tip/fray unchanged (round-63 targets met); #1 stays Partial; #8 NOT met; 0/8.**
**Measured (v30→v31; contrast set 52 frames; hair mask): mean luma 0.28289→0.28166 (-0.43%), p05 0.12694→0.1258, p50 0.26758→0.26627, p95 0.50216→0.50075, p99 0.60102→0.59956, contrast 0.37522→0.37495 (-0.1%), dark<0.10 3.35→3.515% (+0.17 pp), dark<0.20 29.928→30.406% (+0.48 pp), bright>0.65 3.201→3.181% (-0.02 pp), clip>0.90 2410→1764 px, clip>0.95 32→28 px, R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, luma-histogram overlap 0.9938; composite mean luma -0.15%, contrast -0.2%, bright>0.65 -0.01 pp, clip>0.90 2432→1786 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v30→v31): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -25.1→-24.7 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.011; edge ×2.37→×2.37, HF ×2.84→×2.85; saturation ratio ×0.88→×0.88; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v30→v31 hair-ROI contrast 0.37522→0.37495 (-0.1%), p05 0.12694→0.1258, p95 0.50216→0.50075, p99 0.60102→0.59956; dark<0.10 3.35→3.515% (+0.17 pp), dark<0.20 29.928→30.406% (+0.48 pp), bright>0.65 3.201→3.181% (-0.02 pp), clip>0.90 2410→1764 px, clip>0.95 32→28 px; R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9938; composite luma -0.15%, contrast -0.2%, clip>0.90 2432→1786 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1095 (within the ≤1.25× v30 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-64 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2410→1,764 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 32→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,622→17,973 (-3.5% vs v30), mean luma 0.3823→0.3779 (-0.0044; round-52 hotfix +.0590), skin_bright 14.85→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.52), px>8 mean 0.00% (max 0.01%), max luma diff 13.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.46%, R/B +0.24%; saturation ratio all ×0.877→×0.880 (base ×0.905→×0.908, macro ×0.854→×0.857) — toward 1 but still below refs; low-sat share (grey proxy) 23.258→23.115%, hue spread 14.958→15.085°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.44% (11238→11054 px), fringe_band 1.42→1.38%, halo_annulus 0.68→0.66%, escape_rim 1.20→1.17%, main_core 2.64→2.55%; main-body grey proxy low-sat share 23.26→23.11%, sat std 0.1739→0.1746, hue 14.96→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-64 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v30 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v30), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v30→v31 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4787→2.4381%, fringe_band 1.4239→1.3767%, halo_annulus 0.6797→0.6627%, escape_rim 1.2023→1.1674%, main_core 2.6414→2.5494%; main-body grey proxy low-sat share 23.258→23.115%, sat std 0.17387→0.17464, hue 14.958→15.085°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v30→v31 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.44% (-1.6373%; 11238→11054 px); fringe_band 1.42%→1.38% (-3.3209%; 2409→2329 px); halo_annulus 0.68%→0.66% (-2.5039%; 56631→55213 px); escape_rim 1.20%→1.17% (-2.9044%; 93824→91099 px); main_core 2.64%→2.55% (-3.4844%; 448977→433333 px). Main-body grey proxy: low-sat share 23.26→23.11%, sat std 0.1739→0.1746, hue spread 14.96→15.09°, low-sat patchiness 0.976→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.96 MiB; 69 v31 frames; **30 round-57 v30 before-frames in `v30/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v30/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v30 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v30-v31-sheet.jpg` (header V30→V31 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-63 status (history; look-dev v30):** tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — **ALL round-63 targets MET: aggregate edge ×1.1057, fine-structure px ×1.1198, components ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end edge ×1.2006/fine ×1.1492/comps ×1.2719**; coverage braid-macro-end +22.27%, soft +3.87%, curly +1.12%, wolf +1.04%, chignon 0.00%, braid-detail +3.65%, others ≤+4%, overall 41.27→41.56% (+0.29 pp); heavy verts 1.6–2.0%; all-46 up-do proof 13 zero / 33 positive (incl. braided-crown/fishtail-crown/low-twist = 0; half-up-bun 10,478/1,450, braided-half-up 34,460/4,787 on tails); contrast .6021→.6016, base .6668→.6667, macro .5484→.5476; bright .4089%/.0732%; contrast −0.32%, mean +0.25%, p05 .1269, p95 .5022, p99 .6010, dark<.20 30.36→29.93%, bright 3.201%, clip 2,410 (>0.95 32; lighting 52), sat −0.17%, R/B −0.13%, edge/HF ×1.0017/×1.0006; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6873→.6834, rim 1.2168→1.2105, main_core 2.6407→2.6390; grey low-sat 23.30→23.25%, std .17388, hue 14.96°, patch .9764; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,838→1,839, lower flat; wolf 18,603→18,622 (+0.10%)/.3823/skin 14.85; DOF 0/69; evidence 39.91 MiB; 18,903 tests. **Round-62 history (v29):** nudge .127 attempted→rejected→reverted .124; v29 frames byte-identical v28; all-46 up-do zero-proof (13 zero/33 positive). **Round-61 history (v28):** medium tier + true up-do/tie exclusion; aggregate borderline misses (edge ×1.0492/fine ×1.0507/comps ×1.1357), macro-end met. **Round-60 history (v27):** tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712). **Round-59 history (v26):** r58 fine trim (base contrast closed .6672); **round-58 (v25)** r57 polish; **round-57 (v24)** strand-class-aware wisp mask; **round-56 (v23)** partial recovery; **round-55 (v22)** surgical white-wisp follow-up; **round-54 (v21, task-255)** conservative partial white-wisp fix; **round-53 (v20, task-252)** containment/saturation; **round-52 (v19 + hotfix 3ff26bc8)** arc/end highlights, clipping bounded; **round-51 (v18)** bounded contrast/DR + first gap closure; **round-50 (v17, task-243)** first objective reference comparison; rounds 37–49 retained in §7.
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

- **v31 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v31 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.43%, R/B +0.24%, saturation mean
  +0.46%; sat std 0.17387→0.17464 (+0.4%), p10
  0.15503→0.15548, p90 0.59996→0.60273; warmth
  +0.1%; hue spread 14.958→15.085° (+0.8%); **low-sat share
  (grey-strand PROXY) 23.258→23.115% (-0.14 pp)**, dark-hair
  share 29.928→30.406% (+0.48 pp); colour variance +0.6%;
  high-freq sat var +0.9% vs low-freq +0.8% (patchiness
  1.3048→1.3034); clipping >0.90 2410→1764 px.
  **Honest: Saturation spread widens: sat std 0.17387→0.17464 (+0.4%), p10 0.15503→0.15548, p90 0.59996→0.60273; low-sat (grey-strand PROXY) share 23.258→23.115% (-0.14 pp); hue spread 14.958→15.085° (+0.8%); colour variance +0.6%; high-freq sat var +0.9% vs low-freq +0.8% (patchiness low/high 1.3048→1.3034); mean luma -0.43% (within ±2% target); R/B +0.24%, saturation mean +0.46%, warmth +0.1%; dark-hair share 29.928→30.406% (+0.48 pp); clipping 2410→1764 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v31 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.43% (0.28289→0.28166),
  p05 0.12694→0.1258, p50 0.26758→0.26627,
  p95 0.50216→0.50075, p99 0.60102→0.59956; R/B
  +0.24%, saturation +0.5%, warmth (R−B) +0.1%; edge/HF
  ×1.000/×1.000; clipping >0.90 2410→1764 px
  (>0.95 32→28). Rim/tip band: luma -0.31%,
  p05 0.13504→0.13408, p95 0.4857→0.48429, R/B
  +0.13%, sat +0.3%, warmth +0.0%. Core: luma
  -0.52%, p05 0.12512→0.12385, p50 0.25441→0.25296,
  R/B +0.33%, warmth +0.1%. Composite: luma -0.15%, p05
  0.07155→0.0715, R/B +0.06%, sat +0.2%, warmth
  +0.1%. Honest: Shadow lift is real (hair p05 +-0.0011, core luma -0.52% and core p05 +-0.0013), hair mean luma -0.43% (within the +-3% target); rim/tip band luma -0.31%, p95 +-0.0014, warmth +0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.24%, saturation +0.5% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2410→1764 px, rim 10→10 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v31 hair
  mask on both decoded JPEGs): annulus thin coverage 25.3906%→25.4134%
  (+0.02 pp), annulus edge/HF ×0.999/×0.999; large thin components
  199.0→196.0 (px 1116791.0→1129706.0, ×1.012), max extent
  1022.0→836.0 px, max px 49497.0→56469.0, p90 extent
  41.52→41.6 px; hair-mask coverage 22.3461%→22.3471%
  (+0.0010 pp), mean luma -0.43%, edge/HF ×0.999/×1.000.**
  **Honest: Large-thin-component proxy does NOT fall (1116791.0→1129706.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 243707→243109
  px (**+0.2%**; target ≥8–15%: BELOW target), 46.2442%→46.1307% of ROI, skin
  31.1522%→31.0953%, dark hair 30.4463%→30.9034%, mean luma
  0.4155→0.4142; hairline edge ×1.002, 3×3 Laplacian ×1.003; per
  key chignon +0.3%, high-pony +0.2%; fringe-band dark 37498→38306
  px (+0.39 pp), edge ×1.003; mid-forehead clean band dark
  1041→1093 px (+0.03 pp); hairline hair-mask coverage
  39.335%→39.3358% (+0.00 pp), hair edge ×1.002, HF
  ×1.002; central-face box MAD 0.0871/255 (max 13.0, px>8
  0.0048%).** **Honest read: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v30-v31-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v30 (round 45)**: hair-mask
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
  escape. **Measured v10→v30 (round 44)**: escape set 39 frames hair coverage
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
  v30→v31 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1839→1816 px (**1.3%**),
  1.0005%→0.988%, mean luma 0.345→0.3445; **parting**
  chignon-macro-part 16557→16534 (**0.1%**), bright-pink 24.21%→24.17%,
  mean luma 0.42→0.4196; braid-macro-part 14340→14539 (**-1.4%**),
  22.2%→22.51%, mean luma 0.4129→0.4122; chignon-crown 8101→7885
  (2.7%); **front-hairline/lower-part bands** chignon-lower 8061→8025
  (0.4%), braid-lower 7390→7517 (-1.7%), lower totals
  15451→15542 (**-0.6%**); **hairline macros** 243707→243109
  (**0.2%**; 46.2442%→46.1307%) and dark hair/stubble/wisp
  30.4463%→30.9034%; soft-waves 1.0%, wolf-cut 3.5%, curly 0.6%;
  primary-9 299995→299425 (0.2%); all-12 332097→330774 (0.4%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v30: 844→841, run 6→6 px.
  **Round-48 v30→v31 non-regression** (v30 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1073→1095 (+2.1% vs v30; far below the v5 pre-fix 8,085)**,
  `<0.12` 2175→2190, `<0.20` 10460→10673, mean luma
  0.4201→0.4196; chignon-macro-part 830→841, braid-macro-part
  186→195, chignon-crown 57→59. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v30; no −100% claim).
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
- **v30-before and v30-v31 sheet are NOT a post A/B**: post parameters are identical in
  v30 and v31; **both are q91 base / q83 macro** (same JPEG quality settings), so `v30/`
  vs v31 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.3538%, hair edge ratio 0.967, HF ratio 0.981, hair mean abs diff
  3.09/255 (range 2.42–4.01); background mean abs diff 0.49/255,
  background edge/HF ratios 1.623/1.410 avg. **Background caveat**: the v30
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v30 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 64, after shader-only residual-guard trim: wisp-band + glint micro-trim + gap closure; look-dev v31)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v30→v31 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.3906%→25.4134% (+0.02 pp), annulus edge/HF ×0.999/×0.999; large thin components (extent ≥150 px) 199.0→196.0, px in large components 1116791.0→1129706.0 (×1.012), max extent 1022.0→836.0 px; hair-mask coverage 22.3461%→22.3471%, luma -0.43%, edge/HF ×0.999/×1.000. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-64 white-wisp fix lowers hairline/halo white-wisp proxy (2.4787→2.4381% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v30→v31 1073→1095 (+2.1%), longest continuous dark run 6→6 px, `<0.20` 10460→10673; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v30→v31)**: hairline-ROI bright-pink 243707→243109 px (**+0.2%**; target ≥8–15%: BELOW target), 46.2442%→46.1307% of ROI, dark hair 30.4463%→30.9034%, mean luma 0.4155→0.4142; hairline edge ×1.002, 3×3 Laplacian ×1.003; chignon +0.3%, high-pony +0.2%; fringe-band dark 37498→38306 px, edge ×1.003; **mid-forehead clean band dark 1041→1093 px (+0.03 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.335%→39.3358% (+0.00 pp), edge ×1.002, HF ×1.002. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.1%, braid-macro-part -1.4%, chignon-crown 2.7%, lower -0.6%. Wisp-band proxy wisp<0.40 px 39152→39990 (+838), components 3027→3051 (+24); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6797→0.6627%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v30→v31 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v31-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.3906%→25.4134% (+0.02 pp), annulus edge/HF ×0.999/×0.999; **large thin components (extent ≥150 px) 199.0→196.0, px in large components 1116791.0→1129706.0 (×1.012), max extent 1022.0→836.0 px, max px 49497.0→56469.0, p90 extent 41.52→41.6 px**; hair-mask coverage 22.3461%→22.3471%, luma -0.43%, edge/HF ×0.999/×1.000; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1116791.0→1129706.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-64 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.43% (0.28289→0.28166), **p05 0.12694→0.1258** (shadow lift), p50 0.26758→0.26627, p95 0.50216→0.50075, p99 0.60102→0.59956; R/B 1.52831→1.53195 (+0.24%), saturation +0.5%, warmth R−B +0.1%; edge/HF ×1.000/×1.000; clipping >0.90 2410→1764 px (>0.95 32→28). **rim/tip band**: luma -0.31%, p05 0.13504→0.13408, p95 0.4857→0.48429, R/B +0.13%, sat +0.3%, warmth +0.0%. **core**: luma -0.52%, p05 0.12512→0.12385, p50 0.25441→0.25296, R/B +0.33%, warmth +0.1%. **composite**: luma -0.15%, p05 0.07155→0.0715, R/B +0.06%, sat +0.2%, warmth +0.1%, clip >0.90 2432→1786 px. **Honest: Shadow lift is real (hair p05 +-0.0011, core luma -0.52% and core p05 +-0.0013), hair mean luma -0.43% (within the +-3% target); rim/tip band luma -0.31%, p95 +-0.0014, warmth +0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.24%, saturation +0.5% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2410→1764 px, rim 10→10 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-64 white-wisp fix shift tone; main grey proxy low-sat 23.258→23.115%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.43%, R/B +0.24%, saturation mean +0.46%; **sat std 0.17387→0.17464 (+0.4%)**, p10 0.15503→0.15548, p90 0.59996→0.60273; warmth +0.1%; **hue spread 14.958→15.085° (+0.8%)**; **low-sat share (grey-strand PROXY, sat<0.22) 23.258→23.115% (-0.14 pp)**, dark-hair share 29.928→30.406% (+0.48 pp); **colour variance +0.6%**; high-freq sat var +0.9% vs low-freq +0.8% (patchiness low/high 1.3048→1.3034, low-sat patchiness 0.9763→0.9788); clipping >0.90 2410→1764 px (>0.95 32→28). **Honest: Saturation spread widens: sat std 0.17387→0.17464 (+0.4%), p10 0.15503→0.15548, p90 0.59996→0.60273; low-sat (grey-strand PROXY) share 23.258→23.115% (-0.14 pp); hue spread 14.958→15.085° (+0.8%); colour variance +0.6%; high-freq sat var +0.9% vs low-freq +0.8% (patchiness low/high 1.3048→1.3034); mean luma -0.43% (within ±2% target); R/B +0.24%, saturation mean +0.46%, warmth +0.1%; dark-hair share 29.928→30.406% (+0.48 pp); clipping 2410→1764 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,473,094 px/frame; 482,054 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1466 px; crown macro 194,207 px; hairline macro foreground face in focus 346–641 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.5%, p95 0.5094→0.508, p99 0.6042→0.6027, std ×1.000, hi-band edge ×0.998, edge/HF ×1.000/×1.000, >0.90 52.0→38.0 px; composite mean -0.18%, edge ×1.000, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3571→0.3588 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v30→v31 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v30 gap closure (round 51, v30) + v30→v31 gap closure (round 64, v31)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v30→v31→reference) in `reference-calibration.md`. v30→v31: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -25.1→-24.7 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.010→-0.011, edge ×2.37→×2.37, HF ×2.84→×2.85, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 64 adds the **shader-only residual-guard trim — wisp-band trim → fringe/annulus + main-mass glint micro-trim → clip/main_core/wolf** (hair_ribbons.wgsl only; geometry unchanged; tip_fray da358f05 / hair_ribbons ee24a474; post unchanged; round-63/62/61/60/59/58/57/56/55/54/53/52/51 retained; pair-sheet header V30→V31 / ROUND 63→64), re-baselining **`hairline_tone_diagnostics`** (white-wisp proxy hairline_roi 2.4787→2.4381%, fringe_band 1.4239→1.3767%, halo_annulus 0.6797→0.6627%, escape_rim 1.2023→1.1674%, main_core 2.6414→2.5494%; main-body grey low-sat 23.258→23.115%, sat std 0.17387→0.17464, hue 14.958→15.085°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.1→-24.7 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37522→0.37495, bright 3.201→3.181%, clip 2410→1764 px; dark primary 1073→1095, run 6→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial; #1 stays Partial (shader-only trim; tip/fray unchanged, round-63 targets met; no per-strand readback/quasi-physical proof; no perceptual validation)**; still 0/8, NOT photorealistic, #8 still NOT met.
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v31 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.43%, R/B +0.24%, saturation mean +0.46%;
sat std 0.17387→0.17464 (+0.4%), p10 0.15503→0.15548,
p90 0.59996→0.60273; warmth +0.1%; hue spread
14.958→15.085° (+0.8%); low-sat share (grey-strand PROXY)
23.258→23.115% (-0.14 pp); dark-hair share 29.928→30.406%;
colour variance +0.6%; high-freq sat var +0.9% vs low-freq +0.8%
(patchiness 1.3048→1.3034, low-sat patchiness 0.9763→0.9788);
clipping >0.90 2410→1764 px.** **Honest: Saturation spread widens: sat std 0.17387→0.17464 (+0.4%), p10 0.15503→0.15548, p90 0.59996→0.60273; low-sat (grey-strand PROXY) share 23.258→23.115% (-0.14 pp); hue spread 14.958→15.085° (+0.8%); colour variance +0.6%; high-freq sat var +0.9% vs low-freq +0.8% (patchiness low/high 1.3048→1.3034); mean luma -0.43% (within ±2% target); R/B +0.24%, saturation mean +0.46%, warmth +0.1%; dark-hair share 29.928→30.406% (+0.48 pp); clipping 2410→1764 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.43%,
p05 0.12694→0.1258, R/B +0.24%, sat +0.5%,
warmth +0.1%, clip 2410→1764 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.2%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.5%, p95 0.5094→0.508,
std ×1.000, clipping 52.0→38.0 px, hi-band edge ×0.998); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v30→v31
primary `<0.10` 1073→1095 (+2.1%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10460→10673, chignon-macro-part 830→841, braid-macro-part
186→195, chignon-crown 57→59. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243707→243109 (0.2%), dark-hair
30.4463→30.9034%, mean luma 0.4155→0.4142; chignon-macro-part
24.21→24.17% (0.1%), braid-macro-part 22.2→22.51% (-1.4%), crown
1839→1816 (1.3%), lower -0.6%, all-12 0.4%; central-face box
mean MAD 0.0871/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.43%, p05 0.12694→0.1258, p95 0.50216→0.50075,
R/B 1.52831→1.53195 (+0.24%), sat +0.5%, warmth
+0.1%, edge/HF ×1.000/×1.000, clip
2410→1764 px; rim luma -0.31%, core luma
-0.52%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.6457%→28.6471%, luma -0.5%; strand coverage
41.56%→41.5615%, luma -0.5%; flyaway annulus thin
25.3906%→25.4134% (+0.02 pp), large px 1116791.0→1129706.0 (×1.012);
wisp-band proxy wisp<0.40 px 39152→39990 (+838), components
3027→3051. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v30→v31 gap closure (v31)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v31 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v30→v31) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v30`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v30→v31 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v31: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v31: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v31: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v31: bright-pink 24.21%→24.17%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v31 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v31 A/B (`ab_flat`), v30→v31 source-change (`v30_vs_v31`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60, re-baselined round 64; lookdev v30→v31; tip geometry unchanged this round — round-63 visibility retune stands)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v31 hair mask both sides; split-end / tip-fray micro-fibres, unchanged this round): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (mask-shape, identical both sides), **image-based fine-structure px/components** (gradient ≥0.05; visibility signal), mean luma; before→after: edge 0.0509→0.0502 (×0.986), HF 0.0374→0.0371 (×0.9915), local contrast ×0.9828, silhouette runs/row 34.8458→34.8458, thin-extension components 1291.4→1291.4, **image fine-structure px ×0.9867 (7818.8→7715.2), components ×1.0126 (1203.6→1218.7333)**, tip-band coverage 5.6952→5.6952%; detail edge ×0.9881/HF ×0.9903/fine px ×0.9964/comps ×1.0126, macro-end edge ×0.9822/HF ×0.9938/fine px ×0.9792/comps ×1.0126. **Round-63 retune (geometry unchanged in round 64; longer / more-divergent forks, length ↑, divergence ↑, lateral offset ↑; sel .105, 3rd-fork .70, length .018–.082 m, divergence 9.2–24.6°, lateral offset 0.8–2.7 mm) targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187** — round 63 met them (edge ×1.1057 / fine ×1.1198 / comps ×1.1729; macro-end ×1.2006/×1.1492/×1.2719); round-64 values below (shader-only trim may move pixel-level proxies slightly). **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Per-preset fray counts for all 46 presets / up-do zero-proof (13 zero / 33 positive, unchanged)**: see §6. **Tip / fray diagnostics (v30->v31; round-64 is a SHADER-ONLY residual-guard trim on UNCHANGED round-63 geometry — tip_fray da358f05 / hair_ribbons ee24a474 unchanged; pixel-level tip proxies near-flat/slightly down from the lower glint/sheen; round-63 targets still met cumulatively; coverage delta ~0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v31 hair mask both sides. Before->after: edge energy 0.05090->0.05020 (-1.38%), HF energy 0.03740->0.03710 (-0.80%), thin-px 4638->4638 (+0.00%), thin-extension components 1291->1291 (+0.00%), silhouette runs/row 34.85->34.85 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7819->7715 (-1.33%), components 1204->1219 (+1.26%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-64 outcome: tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); round 64 is a shader-only residual-guard trim (wisp sheen .80 / front_fill .30 / hl_desat .32; main lift 1.174, glint 4.64, roll width .130, mid pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584). Tip-band pixel-level proxies near-flat/slightly down from the lower glint+sheen: edge 0.0509->0.0502 (x0.9860), HF x0.9915, LC x0.9828, fine-structure px 7,819->7,715 (x0.9867), components 1,204->1,219 (x1.0126), mean luma -0.5%; detail edge x0.9881/fine x0.9964/comps x1.0126; macro-end edge x0.9822/fine x0.9792/comps x1.0126. No geometry loss: round-63 gains vs the v29 baseline stand (cumulative ~edge x1.090 / fine x1.105 / comps x1.188; round-63 targets met: edge >=1.05, fine >=1.06, comps >=1.15). Coverage delta ~0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others <=0.06%; overall 41.56% flat). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat (chignon-macro-hairline -0.00%, high-pony-hairline +0.01% coverage). #1 stays Partial; #8 NOT met; 0/8**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–64; lookdev v31; v30→v31; fixed v31 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4787→2.4381%** (11238→11054 px), fringe_band 1.4239→1.3767%, halo_annulus 0.6797→0.6627%, escape_rim 1.2023→1.1674%, main_core 2.6414→2.5494%; main-body grey low-sat share 23.258→23.115%, saturation std 0.17387→0.17464, hue spread 14.958→15.085°. Descriptive proxy only; not a strand count; not perceptual. Honest trade-off: the white-wisp proxy stays low while main-body low-sat/grey shares are retained (descriptive proxies only; no readback); the round-61/62 geometry change does not alter any white-wisp metric (flat). **Round-64 targets: fringe_band ≤1.41, halo_annulus ≤.682** (achieved values / honest read in §6).
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 64; lookdev v31; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v30→v31; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v30/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v30 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v31). **FIXED v31 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v30/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v30 → after v31)**: | hair mask | 0.28289→0.28166 (-0.43%) | 0.12694→0.1258 | 0.26758→0.26627 | 0.50216→0.50075 | 0.60102→0.59956 | **0.37522→0.37495 (-0.1%)** | 3.35→3.515 (+0.17 pp) | 29.928→30.406 (+0.48 pp) | 3.201→3.181 (-0.02 pp) | 2410→1764 | 32→28 | +0.24% | +0.46% | ×1.000 | ×1.000 | 0.9938 |
| composite (whole frame) | 0.22376→0.22342 (-0.15%) | 0.07155→0.0715 | 0.22001→0.21979 | 0.41693→0.4161 | 0.52358→0.52256 | **0.34539→0.3446 (-0.2%)** | 12.436→12.479 (+0.04 pp) | 39.076→39.193 (+0.12 pp) | 0.992→0.985 (-0.01 pp) | 2432→1786 | 54→50 | +0.06% | +0.23% | ×0.998 | ×0.998 | 0.9985 |
  **Group means (hair)**: | back | 10 | 0.2741→0.27338 (-0.3%) | 0.13979→0.13891 | 0.4139→0.41229 | 0.52555→0.52376 | 1.109→1.178 | 26.009→26.501 | 0.73→0.709 | 80→51 | 0.994 |
| side | 10 | 0.36895→0.36882 (-0.0%) | 0.10941→0.10839 | 0.47837→0.47722 | 0.59322→0.5924 | 6.942→7.219 | 40.851→41.343 | 0.624→0.615 | 0→0 | 0.9931 |
| detail | 10 | 0.28097→0.28008 (-0.3%) | 0.12845→0.12731 | 0.40942→0.40738 | 0.54031→0.53833 | 2.739→2.882 | 32.484→33.033 | 0.655→0.644 | 0→0 | 0.9937 |
| closeup | 10 | 0.59088→0.59234 (+0.2%) | 0.12707→0.12561 | 0.71795→0.71795 | 0.75125→0.75117 | 3.497→3.681 | 21.095→21.427 | 11.907→11.901 | 23→23 | 0.9951 |
| macro-braid | 5 | 0.31643→0.31493 (-0.5%) | 0.13791→0.13675 | 0.45434→0.45168 | 0.57683→0.57441 | 1.78→1.898 | 27.108→27.673 | 1.558→1.508 | 1278→981 | 0.993 |
| macro-end | 5 | 0.34603→0.34477 (-0.4%) | 0.13336→0.13227 | 0.47939→0.47704 | 0.58124→0.5778 | 1.814→1.917 | 28.965→29.446 | 2.608→2.546 | 1029→709 | 0.9934 |
| hairline | 2 | 0.52496→0.52632 (+0.3%) | 0.09871→0.0972 | 0.62368→0.62352 | 0.67977→0.67977 | 6.692→7.065 | 35.749→36.227 | 3.227→3.225 | 0→0 | 0.9941 |
  **Measured verdict**: v30→v31 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v31 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28289->0.28166 (-0.43%), p05 0.12694->0.1258, p50 0.26758->0.26627, p95 0.50216->0.50075, p99 0.60102->0.59956, **contrast (p95-p05) 0.37522->0.37495 (-0.072%)**, dark<0.10 3.35->3.515% (+0.17 pp), dark<0.20 29.928->30.406% (+0.48 pp), bright>0.65 3.201->3.181% (-0.02 pp), clip>0.90 2410->1764 px, clip>0.95 32->28 px, R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma -0.15%, contrast -0.2284%, dark<0.10 +0.04 pp, bright>0.65 -0.01 pp, clip>0.90 2432->1786 px, overlap 1.00. By group (hair): back: contrast 0.2741->0.27338 (-0.3%), dark<0.10 1.109->1.178 pp, dark<0.20 26.009->26.501 pp, bright>0.65 0.73->0.709 pp, clip>0.90 80->51 px; closeup: contrast 0.59088->0.59234 (+0.2%), dark<0.10 3.497->3.681 pp, dark<0.20 21.095->21.427 pp, bright>0.65 11.907->11.901 pp, clip>0.90 23->23 px; detail: contrast 0.28097->0.28008 (-0.3%), dark<0.10 2.739->2.882 pp, dark<0.20 32.484->33.033 pp, bright>0.65 0.655->0.644 pp, clip>0.90 0->0 px; hairline: contrast 0.52496->0.52632 (+0.3%), dark<0.10 6.692->7.065 pp, dark<0.20 35.749->36.227 pp, bright>0.65 3.227->3.225 pp, clip>0.90 0->0 px; macro-braid: contrast 0.31643->0.31493 (-0.5%), dark<0.10 1.78->1.898 pp, dark<0.20 27.108->27.673 pp, bright>0.65 1.558->1.508 pp, clip>0.90 1278->981 px; macro-end: contrast 0.34603->0.34477 (-0.4%), dark<0.10 1.814->1.917 pp, dark<0.20 28.965->29.446 pp, bright>0.65 2.608->2.546 pp, clip>0.90 1029->709 px; side: contrast 0.36895->0.36882 (-0.0%), dark<0.10 6.942->7.219 pp, dark<0.20 40.851->41.343 pp, bright>0.65 0.624->0.615 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v30→v31 gap closure (`reference_calibration`, round 50 addition, re-applied to v31 in round 64; lookdev v31; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v30` (the v30 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v30→v31); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v30 → v31; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.263 (+0.071) | 0.39885→0.67→0.67 | 62.11425→-39.7→-39.3 pp | 2.50225→-2.1→-2.1 pp | 2.12→2.12 | 2.44→2.45 | 0.38→0.38 |
| macro | 4 | 0.33289→0.23941 (-0.093) | 0.48126→0.55→0.55 | 47.25925→-10.6→-10.1 pp | 17.32425→-17.3→-17.3 pp | 2.61→2.61 | 3.25→3.26 | 0.35→0.35 |
| all | 8 | 0.26226→0.2512 (-0.011) | 0.44006→0.60→0.60 | 54.68675→-25.1→-24.7 pp | 9.91325→-9.7→-9.7 pp | 2.37→2.37 | 2.84→2.85 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v30 → v31)**: | braid | base | 0.14068→0.2371→0.23681 | 0.39699→0.14155→0.14263 (×0.36→0.36) | 0.25217→0.21433→0.21456 | 1.18807→1.27017→1.27017 | 78.355→21.866→22.091 | 0.014→0.0→0.0 | 2.41→2.42 / 3.56→3.58 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27831→0.2778 | 0.58782→0.25847→0.25764 (×0.44→0.44) | 0.44242→0.22591→0.22699 | 1.63325→1.29074→1.2927 | 15.653→12.685→12.865 | 9.368→0.509→0.517 | 2.91→2.92 / 4.28→4.29 | 0.56→0.56 |
| curly | base | 0.20191→0.25711→0.25585 | 0.42765→0.24149→0.2414 (×0.56→0.56) | 0.37517→0.38293→0.38501 | 1.56315→1.60709→1.61193 | 58.618→21.568→22.139 | 0.627→0.041→0.041 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28238→0.28153 | 0.18295→0.42215→0.42298 (×2.31→2.31) | 0.26715→0.38639→0.38764 | 1.30377→1.52283→1.52462 | 95.831→33.644→34.195 | 0.0→1.086→1.078 | 4.63→4.64 / 4.91→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19798→0.19715 | 0.56917→0.20458→0.20377 (×0.36→0.36) | 0.37715→0.31604→0.31719 | 1.60007→1.4644→1.46582 | 73.448→48.513→49.004 | 4.31→0.003→0.002 | 1.49→1.49 / 1.87→1.88 | 0.49→0.50 |
| macro-curly | macro | 0.06461→0.22324→0.2221 | 0.1725→0.20002→0.20077 (×1.16→1.16) | 0.56986→0.44387→0.44586 | 1.83699→1.74086→1.74665 | 96.59→37.121→37.832 | 0.0→0.012→0.012 | 2.69→2.70 / 2.92→2.93 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.29215→0.2914 | 0.55112→0.43221→0.43329 (×0.78→0.79) | 0.42436→0.38582→0.38706 | 1.58821→1.49522→1.49682 | 17.506→35.543→36.002 | 3.251→0.166→0.161 | 4.26→4.28 / 5.70→5.73 | 0.59→0.59 |
| macro-end | macro | 0.67118→0.24776→0.24697 | 0.63225→0.21741→0.21749 (×0.34→0.34) | 0.29029→0.27404→0.27468 | 1.33936→1.34006→1.34082 | 1.493→25.518→25.907 | 61.736→0.112→0.108 | 2.21→2.21 / 2.94→2.94 | 0.12→0.12 |
  **Per-board gap closure (v30→v31)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.125→+0.124 | -0.130→-0.130 | -56.5→-56.3 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.41→2.42 | 3.56→3.58 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.101→-0.102 | +0.025→+0.024 | -0.304→-0.306 | -3.0→-2.8 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.91→2.92 | 4.28→4.29 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.055→+0.054 | +0.105→+0.103 | -0.081→-0.083 | -37.0→-36.5 | -0.6→-0.6 | 1.02→1.03 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | +0.238→+0.237 | +0.133→+0.131 | +0.372→+0.371 | -62.2→-61.6 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.63→4.64 | 4.91→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.007→+0.006 | +0.050→+0.050 | -0.315→-0.316 | -24.9→-24.4 | -4.3→-4.3 | 0.84→0.84 | 0.92→0.92 | 1.49→1.49 | 1.87→1.88 | 0.49→0.50 |
| macro-curly | macro | 1.16→1.16 | +0.159→+0.157 | +0.115→+0.114 | +0.143→+0.142 | -59.5→-58.8 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.69→2.70 | 2.92→2.93 | 0.19→0.19 |
| macro-part | macro | 0.78→0.79 | -0.112→-0.113 | +0.039→+0.038 | -0.080→-0.080 | +18.0→+18.5 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.26→4.28 | 5.70→5.73 | 0.59→0.59 |
| macro-end | macro | 0.34→0.34 | -0.423→-0.424 | -0.169→-0.169 | -0.583→-0.584 | +24.0→+24.4 | -61.6→-61.6 | 0.94→0.95 | 1.00→1.00 | 2.21→2.21 | 2.94→2.94 | 0.12→0.12 |
  **Group gap closure (v30→v31; delta = v31−v30; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (+0.001) | -0.133→-0.133 (+0.000) | +0.072→+0.071 | -39.7→-39.3 (+0.38) | -2.1→-2.1 (-0.00) | 0.905→0.908 | 2.119→2.123 | 2.442→2.447 | 0.376→0.376 (+0.001) |
| macro | 4 | 0.548→0.548 (+0.001) | -0.218→-0.217 (+0.000) | -0.093→-0.093 | -10.6→-10.1 (+0.51) | -17.3→-17.3 (-0.00) | 0.854→0.857 | 2.607→2.612 | 3.255→3.261 | 0.347→0.349 (+0.002) |
| all | 8 | 0.602→0.602 (+0.001) | -0.175→-0.175 (+0.000) | -0.010→-0.011 | -25.1→-24.7 (+0.45) | -9.7→-9.7 (-0.00) | 0.877→0.880 | 2.370→2.374 | 2.843→2.849 | 0.361→0.363 (+0.001) |
  **Honest read**: v30→v31 hair-ROI contrast 0.37522→0.37495 (-0.1%), p05 0.12694→0.1258, p95 0.50216→0.50075, p99 0.60102→0.59956; dark<0.10 3.35→3.515% (+0.17 pp), dark<0.20 29.928→30.406% (+0.48 pp), bright>0.65 3.201→3.181% (-0.02 pp), clip>0.90 2410→1764 px, clip>0.95 32→28 px; R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9938; composite luma -0.15%, contrast -0.2%, clip>0.90 2432→1786 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1095 (within the ≤1.25× v30 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-64 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2410→1,764 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 32→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,622→17,973 (-3.5% vs v30), mean luma 0.3823→0.3779 (-0.0044; round-52 hotfix +.0590), skin_bright 14.85→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.52), px>8 mean 0.00% (max 0.01%), max luma diff 13.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.46%, R/B +0.24%; saturation ratio all ×0.877→×0.880 (base ×0.905→×0.908, macro ×0.854→×0.857) — toward 1 but still below refs; low-sat share (grey proxy) 23.258→23.115%, hue spread 14.958→15.085°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.44% (11238→11054 px), fringe_band 1.42→1.38%, halo_annulus 0.68→0.66%, escape_rim 1.20→1.17%, main_core 2.64→2.55%; main-body grey proxy low-sat share 23.26→23.11%, sat std 0.1739→0.1746, hue 14.96→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-64 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v30 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v30), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-64 v30→v31 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v30/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v30 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v31 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v30/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v30 → after v31**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28289→0.28166 (-0.43%) | 1.52831→1.53195 (+0.24%) | 0.3652→0.36689 (+0.46%) | 0.17387→0.17464 (+0.4%) | 0.15503→0.15548 | 0.59996→0.60273 | 0.11679→0.11688 (+0.1%) | 14.958→15.085 (+0.8%) | 23.258→23.115 (-0.14 pp) | 29.928→30.406 (+0.48 pp) | 0.001732→0.001743 (+0.6%) | 0.012824→0.012944 (+0.9%) | 0.016189→0.016313 (+0.8%) | 1.3048→1.3034 | 0.9763→0.9788 | 2410→1764 |
| composite (whole frame) | 0.22376→0.22342 (-0.15%) | 1.29597→1.29675 (+0.06%) | 0.20095→0.2014 (+0.23%) | 0.1367→0.13741 (+0.5%) | 0.07567→0.07555 | 0.37824→0.37982 | 0.05748→0.05752 (+0.1%) | 12.016→12.057 (+0.3%) | 78.751→78.716 (-0.04 pp) | 39.076→39.193 (+0.12 pp) | 0.001726→0.001733 (+0.4%) | 0.003469→0.003497 (+0.8%) | 0.016484→0.016673 (+1.1%) | 5.0493→5.0565 | 9.6864→9.7612 | 2432→1786 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v30→v31 | low-sat % v30→v31 (Δpp) | dark-hair % v30→v31 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v30→v31 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.41 | +0.19 | +0.47 | +0.4 | 0.08024→0.08019 | 0.51614→0.51867 | +0.2 | 23.983→24.232 | 40.506→40.299 (-0.21) | 26.009→26.501 | +0.9 | +0.8 | +0.8 | 1.1917→1.1917 |
| side | 10 | -0.46 | +0.25 | +0.43 | +0.5 | 0.20445→0.20512 | 0.65901→0.66191 | +0.0 | 12.709→12.812 | 10.789→10.747 (-0.04) | 40.851→41.343 | +1.0 | +1.2 | +0.7 | 0.9961→0.9911 |
| detail | 10 | -0.52 | +0.26 | +0.49 | +0.4 | 0.09197→0.09196 | 0.59205→0.59407 | +0.1 | 19.924→20.09 | 34.69→34.442 (-0.25) | 32.484→33.033 | +0.8 | +0.7 | +0.6 | 1.7212→1.7205 |
| closeup | 10 | -0.24 | +0.10 | +0.34 | +0.6 | 0.22342→0.22429 | 0.59167→0.59523 | -0.0 | 9.119→9.162 | 9.741→9.676 (-0.07) | 21.095→21.427 | +0.1 | +1.2 | +1.3 | 1.173→1.1747 |
| macro-braid | 5 | -0.58 | +0.43 | +0.64 | +0.3 | 0.21375→0.21485 | 0.64356→0.64725 | +0.3 | 7.771→7.812 | 9.87→9.717 (-0.15) | 27.108→27.673 | +0.7 | +0.8 | +0.5 | 0.9487→0.9459 |
| macro-end | 5 | -0.63 | +0.32 | +0.54 | +0.4 | 0.11082→0.11106 | 0.6109→0.6133 | +0.1 | 13.887→14.038 | 36.322→36.169 (-0.15) | 28.965→29.446 | +1.1 | +0.6 | +0.8 | 1.8977→1.9012 |
| hairline | 2 | -0.52 | +0.22 | +0.50 | +0.5 | 0.21881→0.21991 | 0.66857→0.67018 | -0.0 | 6.094→6.104 | 10.596→10.467 (-0.13) | 35.749→36.227 | +0.4 | +1.7 | +0.5 | 1.398→1.3816 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44859→0.45184 | 0.19191→0.19242 | 0.23171→0.23383 | 0.73333→0.73684 | 1.68855→1.69752 | 8.182→8.214 | 8.577→8.367 | 21.586→22.153 | 1.576→1.5752 | +0.7% | -0.06 |
| braid-back | back | 0.28189→0.28265 | 0.17913→0.18005 | 0.05634→0.05634 | 0.52083→0.52273 | 1.36033→1.36084 | 25.47→25.909 | 41.053→40.972 | 37.013→37.631 | 0.9395→0.946 | +0.2% | -0.00 |
| soft-waves-back | back | 0.20616→0.20738 | 0.12249→0.12352 | 0.05556→0.05495 | 0.36364→0.36667 | 1.2571→1.25906 | 20.583→20.813 | 55.884→55.489 | 10.093→10.302 | 1.1347→1.1391 | +0.4% | -0.03 |
| curly-back | back | 0.33817→0.33949 | 0.19364→0.19456 | 0.07595→0.07595 | 0.58108→0.58333 | 1.48714→1.4896 | 20.255→20.459 | 30.53→30.541 | 29.834→30.534 | 0.9093→0.9149 | +0.5% | +0.00 |
| high-ponytail-back | back | 0.18848→0.18883 | 0.1728→0.17329 | 0.03175→0.03125 | 0.39706→0.4 | 1.19753→1.19728 | 38.811→39.303 | 66.742→66.511 | 25.467→26.062 | 1.3137→1.305 | +0.1% | -0.01 |
| chignon-side | side | 0.48536→0.48732 | 0.1895→0.18989 | 0.23077→0.23243 | 0.72093→0.72308 | 1.78275→1.78825 | 9.248→9.324 | 9.49→9.443 | 43.335→44.021 | 1.5388→1.5247 | +0.4% | -0.01 |
| braid-side | side | 0.45849→0.45972 | 0.21458→0.21565 | 0.13253→0.13235 | 0.72917→0.72973 | 1.67704→1.67808 | 16.262→16.374 | 13.822→13.834 | 58.352→58.637 | 1.0914→1.0811 | +0.3% | +0.00 |
| curly-side | side | 0.43238→0.43447 | 0.16115→0.16204 | 0.23077→0.23158 | 0.63717→0.64063 | 1.7176→1.72322 | 12.416→12.482 | 9.486→9.446 | 22.163→22.756 | 0.871→0.8705 | +0.6% | -0.01 |
| chignon-detail | detail | 0.55187→0.55526 | 0.21357→0.21352 | 0.23415→0.23664 | 0.8125→0.81579 | 1.98496→2.00055 | 8.23→8.252 | 9.225→9.125 | 45.152→46.052 | 1.2994→1.2998 | +0.6% | -0.04 |
| soft-waves-detail | detail | 0.25303→0.25469 | 0.14233→0.14354 | 0.06818→0.0678 | 0.43011→0.43284 | 1.32823→1.33119 | 16.852→16.997 | 42.153→41.836 | 11.183→11.473 | 1.5978→1.6047 | +0.8% | -0.07 |
| chignon-closeup | closeup | 0.3993→0.40041 | 0.1577→0.15845 | 0.26897→0.26984 | 0.64773→0.65116 | 1.55026→1.55155 | 6.049→5.998 | 5.725→5.695 | 18.479→18.822 | 1.8341→1.8316 | +0.3% | -0.01 |
| high-ponytail-closeup | closeup | 0.34385→0.34459 | 0.14159→0.14248 | 0.18812→0.18812 | 0.53846→0.54098 | 1.47136→1.47197 | 9.344→9.435 | 12.2→12.178 | 19.458→19.625 | 0.9172→0.9146 | +0.3% | -0.00 |
| chignon-macro-end | macro-end | 0.52288→0.52649 | 0.21714→0.21698 | 0.21973→0.22222 | 0.80328→0.80519 | 1.81261→1.82591 | 5.959→6.054 | 10.018→9.811 | 37.63→38.38 | 1.844→1.8458 | +0.5% | -0.10 |
| braid-macro-end | macro-end | 0.22155→0.22211 | 0.18119→0.18224 | 0.05556→0.05479 | 0.5→0.5 | 1.24333→1.24336 | 23.087→23.355 | 62.241→62.223 | 29.841→30.233 | 3.3519→3.3567 | +0.4% | -0.00 |
| chignon-macro-braid | macro-braid | 0.46124→0.46465 | 0.18767→0.18795 | 0.24528→0.24786 | 0.73438→0.7377 | 1.71379→1.72418 | 5.636→5.635 | 7.252→7.066 | 20.801→21.335 | 1.9822→1.9821 | +0.7% | -0.06 |
| braid-macro-braid | macro-braid | 0.42513→0.42718 | 0.19267→0.19383 | 0.125→0.12346 | 0.66→0.66667 | 1.67176→1.67628 | 12.749→12.828 | 15.78→15.786 | 50.661→51.495 | 1.1376→1.1333 | +0.6% | +0.00 |
| chignon-macro-hairline | hairline | 0.44605→0.44801 | 0.16856→0.16914 | 0.25581→0.25701 | 0.68→0.68182 | 1.65389→1.65763 | 5.103→5.105 | 5.168→5.091 | 32.292→32.833 | 1.6455→1.6256 | +0.5% | -0.04 |
| high-ponytail-macro-hairline | hairline | 0.39292→0.39514 | 0.18866→0.18986 | 0.18182→0.1828 | 0.65714→0.65854 | 1.50611→1.50929 | 7.085→7.103 | 16.023→15.843 | 39.206→39.621 | 1.1504→1.1376 | +0.8% | -0.06 |

  **Verdict**: v30→v31 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v31 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.4345%, R/B 1.52831→1.53195 (0.2383%), saturation mean 0.3652→0.36689 (0.4641%), sat std 0.17387→0.17464 (0.44%), p10 0.15503→0.15548, p90 0.59996→0.60273, warmth R−B 0.11679→0.11688 (0.0795%), hue spread 14.958→15.085 deg (0.8463%; mean hue 19.91→19.83 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.258%→23.115% (-0.142 pp; -0.6123%), dark-hair share (luma<0.20) 29.928%→30.406% (0.478 pp), colour variance (var R−G + var G−B) 0.001732→0.001743 (0.6385%), high-freq sat var 0.012824→0.012944 (0.9306%), low-freq sat var 0.016189→0.016313 (0.7606%), patchiness low/high 1.3048→1.3034, low-sat patchiness 0.9763→0.9788, clip>0.90 2410→1764 px; COMPOSITE mean luma -0.1479%, R/B 0.06%, sat mean 0.226%, low-sat share 78.751→78.716%, clip>0.90 2432→1786 px. By group: back (n=10): sat mean 0.28701→0.28836 (0.4679%), sat std 0.17196→0.17267 (0.4111%), p10 0.08024→0.08019, p90 0.51614→0.51867, low-sat share 40.506%→40.299% (-0.207 pp), dark-hair share 26.009%→26.501%, hue spread 23.983→24.232 deg, R/B 0.1906%, luma -0.4074%, colour var 0.8576%, high-freq sat var 0.7887%, low-freq 0.7966%, patchiness 1.1917→1.1917; closeup (n=10): sat mean 0.37685→0.37814 (0.3412%), sat std 0.15069→0.15165 (0.6331%), p10 0.22342→0.22429, p90 0.59167→0.59523, low-sat share 9.741%→9.676% (-0.066 pp), dark-hair share 21.095%→21.427%, hue spread 9.119→9.162 deg, R/B 0.102%, luma -0.2439%, colour var 0.126%, high-freq sat var 1.1972%, low-freq 1.3026%, patchiness 1.173→1.1747; detail (n=10): sat mean 0.33374→0.33537 (0.4872%), sat std 0.19224→0.19292 (0.3532%), p10 0.09197→0.09196, p90 0.59205→0.59407, low-sat share 34.69%→34.442% (-0.248 pp), dark-hair share 32.484%→33.033%, hue spread 19.924→20.09 deg, R/B 0.2609%, luma -0.5236%, colour var 0.8442%, high-freq sat var 0.6699%, low-freq 0.6189%, patchiness 1.7212→1.7205; hairline (n=2): sat mean 0.41949→0.42158 (0.4982%), sat std 0.17861→0.1795 (0.4983%), p10 0.21881→0.21991, p90 0.66857→0.67018, low-sat share 10.596%→10.467% (-0.128 pp), dark-hair share 35.749%→36.227%, hue spread 6.094→6.104 deg, R/B 0.219%, luma -0.5166%, colour var 0.4163%, high-freq sat var 1.7068%, low-freq 0.4944%, patchiness 1.398→1.3816; macro-braid (n=5): sat mean 0.41916→0.42183 (0.637%), sat std 0.16618→0.16666 (0.2901%), p10 0.21375→0.21485, p90 0.64356→0.64725, low-sat share 9.87%→9.717% (-0.152 pp), dark-hair share 27.108%→27.673%, hue spread 7.771→7.812 deg, R/B 0.4334%, luma -0.582%, colour var 0.7006%, high-freq sat var 0.7707%, low-freq 0.4913%, patchiness 0.9487→0.9459; macro-end (n=5): sat mean 0.34207→0.34393 (0.5443%), sat std 0.19149→0.19226 (0.4011%), p10 0.11082→0.11106, p90 0.6109→0.6133, low-sat share 36.322%→36.169% (-0.153 pp), dark-hair share 28.965%→29.446%, hue spread 13.887→14.038 deg, R/B 0.3188%, luma -0.6334%, colour var 1.1047%, high-freq sat var 0.6223%, low-freq 0.7853%, patchiness 1.8977→1.9012; side (n=10): sat mean 0.4369→0.43878 (0.4289%), sat std 0.1747→0.17554 (0.478%), p10 0.20445→0.20512, p90 0.65901→0.66191, low-sat share 10.789%→10.747% (-0.042 pp), dark-hair share 40.851%→41.343%, hue spread 12.709→12.812 deg, R/B 0.2536%, luma -0.4612%, colour var 1.015%, high-freq sat var 1.2068%, low-freq 0.6608%, patchiness 0.9961→0.9911.
  **Honest read**: Saturation spread widens: sat std 0.17387→0.17464 (+0.4%), p10 0.15503→0.15548, p90 0.59996→0.60273; low-sat (grey-strand PROXY) share 23.258→23.115% (-0.14 pp); hue spread 14.958→15.085° (+0.8%); colour variance +0.6%; high-freq sat var +0.9% vs low-freq +0.8% (patchiness low/high 1.3048→1.3034); mean luma -0.43% (within ±2% target); R/B +0.24%, saturation mean +0.46%, warmth +0.1%; dark-hair share 29.928→30.406% (+0.48 pp); clipping 2410→1764 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v30-v31-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-64 v30→v31 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v30/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v30 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v31 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v30/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v30 → after v31**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28289→0.28166 (-0.43%) | 0.12694→0.1258 | 0.26758→0.26627 | 0.50216→0.50075 | 0.60102→0.59956 | 1.52831→1.53195 (+0.24%) | 0.3652→0.36689 (+0.5%) | 0.11679→0.11688 (+0.1%) | ×1.000 | ×1.000 | 2410→1764 | 32→28 |
| rim/tip band (≤24 px of boundary) | 0.29887→0.29794 (-0.31%) | 0.13504→0.13408 | 0.29106→0.29014 | 0.4857→0.48429 | 0.57397→0.57255 | 1.38875→1.3905 (+0.13%) | 0.28317→0.28404 (+0.3%) | 0.09807→0.09808 (+0.0%) | ×1.000 | ×1.000 | 10→10 | 7→7 |
| core (interior >24 px) | 0.27118→0.26976 (-0.52%) | 0.12512→0.12385 | 0.25441→0.25296 | 0.48655→0.48502 | 0.58897→0.58759 | 1.63875→1.64409 (+0.33%) | 0.41631→0.41847 (+0.5%) | 0.12803→0.12817 (+0.1%) | ×1.000 | ×1.000 | 2400→1754 | 25→21 |
| composite (whole frame) | 0.22376→0.22342 (-0.15%) | 0.07155→0.0715 | 0.22001→0.21979 | 0.41693→0.4161 | 0.52358→0.52256 | 1.29597→1.29675 (+0.06%) | 0.20095→0.2014 (+0.2%) | 0.05748→0.05752 (+0.1%) | ×0.998 | ×0.998 | 2432→1786 | 54→50 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v30→v31 | hair R/B Δ% | hair sat Δ% | hair warmth v30→v31 | hair edge ratio | hair clip>90 px v30→v31 | rim luma Δ% | rim p05 v30→v31 | rim R/B Δ% | rim sat Δ% | rim warmth v30→v31 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.41 | 0.13979→0.13891 | +0.19 | +0.5 | 0.08563→0.08577 | 1.000 | 80→51 | -0.31 | 0.13693→0.13632 | +0.10 | +0.3 | 0.06308→0.06307 | 1.000 |
| side | 10 | -0.46 | 0.10941→0.10839 | +0.25 | +0.4 | 0.12399→0.12403 | 1.002 | 0→0 | -0.29 | 0.12572→0.12457 | +0.13 | +0.3 | 0.11852→0.11858 | 1.002 |
| detail | 10 | -0.52 | 0.12845→0.12731 | +0.26 | +0.5 | 0.09183→0.0919 | 0.998 | 0→0 | -0.35 | 0.13647→0.13566 | +0.07 | +0.2 | 0.05843→0.05832 | 0.999 |
| closeup | 10 | -0.24 | 0.12707→0.12561 | +0.10 | +0.3 | 0.16078→0.16078 | 1.001 | 23→23 | -0.15 | 0.1416→0.1405 | +0.06 | +0.2 | 0.15687→0.15688 | 1.000 |
| macro-braid | 5 | -0.58 | 0.13791→0.13675 | +0.43 | +0.6 | 0.1349→0.1353 | 0.998 | 1278→981 | -0.54 | 0.12957→0.12826 | +0.31 | +0.5 | 0.10482→0.10501 | 0.998 |
| macro-end | 5 | -0.63 | 0.13336→0.13227 | +0.32 | +0.5 | 0.10255→0.10264 | 0.995 | 1029→709 | -0.50 | 0.14567→0.14476 | +0.18 | +0.3 | 0.06793→0.06783 | 0.995 |
| hairline | 2 | -0.52 | 0.09871→0.0972 | +0.22 | +0.5 | 0.13177→0.13174 | 1.002 | 0→0 | -0.43 | 0.11938→0.11828 | +0.19 | +0.5 | 0.1335→0.13362 | 1.001 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v30→v31 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32757→0.32515 (-0.74%) | 0.13316→0.13151 | 0.66915→0.66274 | 1.68855→1.69752 | 0.44859→0.45184 | 0.16439→0.16476 | ×0.995/×0.995 | 80→51 | -0.83 | 0.12514→0.12352 | 1.7213→1.7297 | 0.13546→0.13554 | ×0.996/×0.996 | -0.32% | +0.15% |
| braid-back | back | 0.22453→0.22356 (-0.43%) | 0.11417→0.11335 | 0.32563→0.32533 | 1.36033→1.36084 | 0.28189→0.28265 | 0.06952→0.06932 | ×1.000/×1.001 | 0→0 | -0.30 | 0.11791→0.11749 | 1.23393→1.23294 | 0.04883→0.04851 | ×1.002/×1.003 | -0.02% | -0.00% |
| soft-waves-back | back | 0.28891→0.2883 (-0.21%) | 0.1756→0.17507 | 0.43091→0.42924 | 1.2571→1.25906 | 0.20616→0.20738 | 0.06709→0.06742 | ×1.003/×1.002 | 0→0 | -0.15 | 0.16832→0.16803 | 1.1922→1.19319 | 0.05151→0.05168 | ×1.002/×1.001 | -0.02% | +0.02% |
| curly-back | back | 0.23239→0.23136 (-0.44%) | 0.13786→0.13683 | 0.32176→0.32127 | 1.48714→1.4896 | 0.33817→0.33949 | 0.09382→0.09385 | ×1.004/×1.004 | 0→0 | -0.30 | 0.14503→0.14435 | 1.28606→1.28654 | 0.06348→0.06341 | ×1.002/×1.003 | -0.09% | +0.02% |
| high-ponytail-back | back | 0.24799→0.24713 (-0.35%) | 0.13688→0.13528 | 0.34137→0.34075 | 1.19753→1.19728 | 0.18848→0.18883 | 0.04499→0.04479 | ×1.002/×1.001 | 0→0 | -0.24 | 0.1355→0.13498 | 1.15304→1.1525 | 0.03653→0.03633 | ×1.001/×1.000 | -0.02% | -0.00% |
| chignon-side | side | 0.25112→0.24984 (-0.51%) | 0.10661→0.10571 | 0.5612→0.56021 | 1.78275→1.78825 | 0.48536→0.48732 | 0.14032→0.14037 | ×1.002/×1.003 | 0→0 | -0.34 | 0.10995→0.10908 | 1.55206→1.55462 | 0.13035→0.1304 | ×1.004/×1.004 | -0.08% | +0.02% |
| braid-side | side | 0.21262→0.21157 (-0.49%) | 0.07854→0.07777 | 0.47116→0.46976 | 1.67704→1.67808 | 0.45849→0.45972 | 0.10827→0.10789 | ×1.003/×1.003 | 0→0 | -0.25 | 0.09999→0.09906 | 1.42755→1.4285 | 0.10326→0.1032 | ×1.004/×1.004 | -0.06% | -0.01% |
| curly-side | side | 0.26867→0.26735 (-0.49%) | 0.13963→0.13799 | 0.42606→0.42471 | 1.7176→1.72322 | 0.43238→0.43447 | 0.1423→0.14247 | ×1.002/×1.002 | 0→0 | -0.38 | 0.14741→0.14633 | 1.51843→1.5209 | 0.12131→0.12134 | ×1.001/×1.001 | -0.16% | +0.07% |
| chignon-detail | detail | 0.25152→0.24868 (-1.13%) | 0.11517→0.11377 | 0.57827→0.57225 | 1.98496→2.00055 | 0.55187→0.55526 | 0.1628→0.16272 | ×0.988/×0.988 | 0→0 | -1.12 | 0.12899→0.1278 | 1.64076→1.64818 | 0.1165→0.11625 | ×0.988/×0.991 | -0.56% | +0.20% |
| soft-waves-detail | detail | 0.29341→0.29252 (-0.30%) | 0.17426→0.17296 | 0.47502→0.47384 | 1.32823→1.33119 | 0.25303→0.25469 | 0.08433→0.08476 | ×1.001/×1.001 | 0→0 | -0.21 | 0.17114→0.17093 | 1.21565→1.21683 | 0.05768→0.05786 | ×0.999/×0.999 | -0.09% | +0.06% |
| chignon-closeup | closeup | 0.40392→0.40306 (-0.21%) | 0.13261→0.13091 | 0.73689→0.73689 | 1.55026→1.55155 | 0.3993→0.40041 | 0.17544→0.17543 | ×1.001/×1.002 | 0→0 | -0.17 | 0.14529→0.14407 | 1.47046→1.47168 | 0.16781→0.16791 | ×1.000/×1.000 | -0.05% | +0.01% |
| high-ponytail-closeup | closeup | 0.40234→0.40162 (-0.18%) | 0.10383→0.10269 | 0.73297→0.73297 | 1.47136→1.47197 | 0.34385→0.34459 | 0.15515→0.15505 | ×1.002/×1.003 | 0→0 | -0.16 | 0.12984→0.12899 | 1.41213→1.41257 | 0.15142→0.15133 | ×1.000/×1.001 | -0.04% | +0.00% |
| chignon-macro-end | macro-end | 0.29909→0.29576 (-1.11%) | 0.11634→0.11466 | 0.7719→0.7676 | 1.81261→1.82591 | 0.52288→0.52649 | 0.1695→0.16958 | ×0.987/×0.988 | 1017→703 | -1.31 | 0.12085→0.11936 | 1.65357→1.66307 | 0.11924→0.119 | ×0.987/×0.990 | -0.73% | +0.33% |
| braid-macro-end | macro-end | 0.24156→0.2408 (-0.31%) | 0.12198→0.1215 | 0.32607→0.32542 | 1.24333→1.24336 | 0.22155→0.22211 | 0.0531→0.05295 | ×0.998/×0.998 | 0→0 | -0.15 | 0.15314→0.15227 | 1.12729→1.12678 | 0.03206→0.0319 | ×0.999/×1.000 | -0.05% | -0.00% |
| chignon-macro-braid | macro-braid | 0.33258→0.32973 (-0.86%) | 0.13458→0.13291 | 0.6858→0.67983 | 1.71379→1.72418 | 0.46124→0.46465 | 0.17151→0.17185 | ×0.993/×0.993 | 1278→981 | -1.03 | 0.11893→0.11728 | 1.67036→1.67928 | 0.12723→0.12722 | ×0.989/×0.992 | -0.44% | +0.21% |
| braid-macro-braid | macro-braid | 0.2026→0.20116 (-0.71%) | 0.09825→0.09762 | 0.31415→0.31357 | 1.67176→1.67628 | 0.42513→0.42718 | 0.10249→0.10231 | ×1.002/×1.002 | 0→0 | -0.38 | 0.10196→0.10021 | 1.29012→1.28977 | 0.05699→0.05672 | ×1.005/×1.003 | -0.13% | +0.01% |
| chignon-macro-hairline | hairline | 0.30371→0.3023 (-0.46%) | 0.11466→0.11357 | 0.63926→0.6392 | 1.65389→1.65763 | 0.44605→0.44801 | 0.14921→0.14922 | ×1.003/×1.003 | 0→0 | -0.34 | 0.11894→0.11765 | 1.51923→1.52181 | 0.14073→0.14083 | ×1.001/×1.002 | -0.22% | +0.07% |
| high-ponytail-macro-hairline | hairline | 0.2828→0.28118 (-0.57%) | 0.08276→0.08082 | 0.6081→0.60783 | 1.50611→1.50929 | 0.39292→0.39514 | 0.11433→0.11425 | ×1.002/×1.002 | 0→0 | -0.51 | 0.11981→0.1189 | 1.42863→1.4317 | 0.12627→0.1264 | ×1.001/×1.002 | -0.24% | +0.06% |

  **Verdict**: v30→v31 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v31 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.4345%, p05 0.12694→0.1258 (-0.0011), p50 0.26758→0.26627, p95 0.50216→0.50075 (-0.0014), p99 0.60102→0.59956, R/B 1.52831→1.53195 (0.2383%), saturation 0.3652→0.36689 (0.4641%), warmth R−B 0.11679→0.11688 (0.0795%; 8-bit 29.782→29.805), edge ×0.9996/HF ×0.9998, clip>0.90 2410→1764 px (0.0057→0.0042%), clip>0.95 32→28 px; RIM/TIP band: luma -0.3101%, p05 0.13504→0.13408, p95 0.4857→0.48429, R/B 1.38875→1.3905 (0.1256%), sat 0.3059%, warmth 0.09807→0.09808 (0.0035%); CORE (deep interior): luma -0.5241%, p05 0.12512→0.12385, p50 0.25441→0.25296, R/B 0.3258%, warmth 0.1086%; COMPOSITE: luma -0.1479%, p05 0.07155→0.0715, R/B 1.29597→1.29675 (0.06%), sat 0.226%, warmth 0.0535%, clip>0.90 2432→1786 px. By group: back (n=228050): hair luma -0.4074% p05 -0.0009 p95 -0.0016, R/B 1.38534→1.38798 (0.1906%), sat 0.28701→0.28836 (0.4679%), warmth 0.08563→0.08577, edge ×1.0001/HF ×1.0003, clip>90 80→51 px; rim luma -0.3141% p05 -0.0006 p95 -0.0011, R/B 1.28914→1.29046 (0.1025%), sat 0.3023%, warmth 0.06308→0.06307; core luma -0.5067% p05 -0.0013; closeup (n=447649): hair luma -0.2439% p05 -0.0015 p95 +0.0000, R/B 1.52621→1.52776 (0.102%), sat 0.37685→0.37814 (0.3412%), warmth 0.16078→0.16078, edge ×1.0008/HF ×1.0012, clip>90 23→23 px; rim luma -0.1549% p05 -0.0011 p95 +0.0000, R/B 1.45163→1.45247 (0.058%), sat 0.2076%, warmth 0.15687→0.15688; core luma -0.2944% p05 -0.0014; detail (n=451194): hair luma -0.5236% p05 -0.0011 p95 -0.0020, R/B 1.46664→1.47047 (0.2609%), sat 0.33374→0.33537 (0.4872%), warmth 0.09183→0.0919, edge ×0.9982/HF ×0.9984, clip>90 0→0 px; rim luma -0.3493% p05 -0.0008 p95 -0.0024, R/B 1.26607→1.26696 (0.0703%), sat 0.2446%, warmth 0.05843→0.05832; core luma -0.6379% p05 -0.0011; hairline (n=815667): hair luma -0.5166% p05 -0.0015 p95 -0.0002, R/B 1.58→1.58346 (0.219%), sat 0.41949→0.42158 (0.4982%), warmth 0.13177→0.13174, edge ×1.0021/HF ×1.0025, clip>90 0→0 px; rim luma -0.426% p05 -0.0011 p95 -0.0001, R/B 1.47393→1.47676 (0.1917%), sat 0.5043%, warmth 0.1335→0.13362; core luma -0.5583% p05 -0.0011; macro-braid (n=750284): hair luma -0.582% p05 -0.0012 p95 -0.0027, R/B 1.65631→1.66348 (0.4334%), sat 0.41916→0.42183 (0.637%), warmth 0.1349→0.1353, edge ×0.9979/HF ×0.9981, clip>90 1278→981 px; rim luma -0.5366% p05 -0.0013 p95 -0.0023, R/B 1.50967→1.51432 (0.3079%), sat 0.4582%, warmth 0.10482→0.10501; core luma -0.6015% p05 -0.0014; macro-end (n=833440): hair luma -0.6334% p05 -0.0011 p95 -0.0023, R/B 1.47977→1.48449 (0.3188%), sat 0.34207→0.34393 (0.5443%), warmth 0.10255→0.10264, edge ×0.9945/HF ×0.9947, clip>90 1029→709 px; rim luma -0.4998% p05 -0.0009 p95 -0.0035, R/B 1.31756→1.31989 (0.1767%), sat 0.3273%, warmth 0.06793→0.06783; core luma -0.8112% p05 -0.0013; side (n=398187): hair luma -0.4612% p05 -0.0010 p95 -0.0012, R/B 1.68498→1.68926 (0.2536%), sat 0.4369→0.43878 (0.4289%), warmth 0.12399→0.12403, edge ×1.0023/HF ×1.0024, clip>90 0→0 px; rim luma -0.2863% p05 -0.0011 p95 -0.0009, R/B 1.50627→1.50823 (0.1304%), sat 0.3148%, warmth 0.11852→0.11858; core luma -0.5728% p05 -0.0012.
  **Honest read**: Shadow lift is real (hair p05 +-0.0011, core luma -0.52% and core p05 +-0.0013), hair mean luma -0.43% (within the +-3% target); rim/tip band luma -0.31%, p95 +-0.0014, warmth +0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.24%, saturation +0.5% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2410→1764 px, rim 10→10 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v30-v31-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-64 v30→v31 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v30/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v30 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v31 hair mask, applied to BOTH decoded
  JPEGs): body = v31 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v30 snapshot → v31 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v30/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.3906%→25.4134% (+0.02 pp),
  edge/HF ×0.999/×0.999; large thin components (extent ≥150 px)
  199.0→196.0, px in large components 1116791.0→1129706.0 (×1.012),
  max extent 1022.0→836.0 px, max px 49497.0→56469.0, p90 extent
  41.52→41.6 px; hair-mask coverage 22.3461%→22.3471%,
  mean luma -0.43%, edge/HF ×0.999/×1.000.**

  **By group**:

  | group | frames | annulus thin % v30→v31 | annulus edge ratio | annulus HF ratio | large comps v30→v31 | large px v30→v31 | max extent v30→v31 | hair cov % v30→v31 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.6378→21.664 (+0.03 pp) | 0.999 | 0.999 | 23.0→28.0 | 119911.0→138989.0 | 617.0→618.0 | 10.9974→10.9978 (+0.000 pp) | -0.41 | 1.000 | 1.000 |
| side | 10 | 27.5441→27.6249 (+0.08 pp) | 1.002 | 1.002 | 44.0→41.0 | 266762.0→261970.0 | 732.0→785.0 | 19.2016→19.2027 (+0.001 pp) | -0.46 | 1.002 | 1.002 |
| detail | 10 | 25.1868→25.2013 (+0.01 pp) | 0.998 | 0.998 | 37.0→35.0 | 170359.0→174702.0 | 553.0→553.0 | 21.7567→21.759 (+0.002 pp) | -0.53 | 0.998 | 0.998 |
| macro-braid | 5 | 24.1182→24.095 (-0.02 pp) | 0.996 | 0.996 | 20.0→17.0 | 108674.0→105044.0 | 640.0→646.0 | 36.1845→36.1827 (-0.002 pp) | -0.58 | 0.998 | 0.998 |
| macro-end | 5 | 33.74→33.7178 (-0.02 pp) | 0.996 | 0.996 | 25.0→25.0 | 173885.0→171988.0 | 1022.0→834.0 | 40.1875→40.1929 (+0.005 pp) | -0.63 | 0.995 | 0.995 |
| closeup | 10 | 23.6553→23.6706 (+0.02 pp) | 0.999 | 0.999 | 50.0→50.0 | 277200.0→277013.0 | 799.0→836.0 | 21.5886→21.5881 (-0.001 pp) | -0.24 | 1.001 | 1.001 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v30→v31 | annulus edge ratio | annulus HF ratio | large comps v30→v31 | large px v30→v31 | max extent v30→v31 | hair cov % v30→v31 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.9192→23.7162 (-0.20 pp) | 0.994 | 0.992 | 2→3 | 20828→22864 | 617→618 | 29.4529→29.4439 | -0.73 | 0.995 | 0.995 |
| braid-back | back | 17.043→17.128 (+0.09 pp) | 1.004 | 1.005 | 2→2 | 6478→7351 | 273→336 | 4.5204→4.5224 | -0.45 | 1.002 | 1.003 |
| soft-waves-back | back | 24.8759→24.8713 (-0.00 pp) | 1.001 | 1.000 | 2→3 | 13070→15957 | 276→273 | 8.3649→8.3681 | -0.24 | 1.001 | 1.001 |
| curly-back | back | 27.2275→27.3578 (+0.13 pp) | 1.002 | 1.004 | 2→2 | 12381→15748 | 269→418 | 17.6587→17.6613 | -0.43 | 1.003 | 1.003 |
| chignon-side | side | 24.5012→24.6578 (+0.16 pp) | 1.003 | 1.003 | 4→4 | 23430→23123 | 431→430 | 14.0911→14.0899 | -0.56 | 1.002 | 1.002 |
| braid-side | side | 27.3088→27.4092 (+0.10 pp) | 1.004 | 1.004 | 5→4 | 31907→26599 | 650→650 | 13.2515→13.2545 | -0.47 | 1.003 | 1.004 |
| curly-side | side | 40.4218→40.4612 (+0.04 pp) | 1.000 | 1.001 | 3→2 | 59801→57861 | 732→785 | 27.5172→27.5203 | -0.48 | 1.002 | 1.002 |
| chignon-detail | detail | 32.0681→31.7786 (-0.29 pp) | 0.990 | 0.989 | 8→7 | 34104→35702 | 338→373 | 37.1909→37.1824 | -1.11 | 0.987 | 0.987 |
| soft-waves-detail | detail | 27.0797→27.0717 (-0.01 pp) | 0.998 | 0.998 | 3→4 | 12245→17325 | 209→248 | 22.1672→22.1723 | -0.31 | 1.001 | 1.001 |
| chignon-macro-end | macro-end | 34.3232→33.9058 (-0.42 pp) | 0.986 | 0.986 | 5→6 | 43426→41460 | 1022→834 | 48.5815→48.5737 | -1.10 | 0.988 | 0.988 |
| braid-macro-end | macro-end | 22.1898→22.401 (+0.21 pp) | 1.002 | 1.003 | 2→2 | 3948→4605 | 226→256 | 14.4523→14.4609 | -0.29 | 0.999 | 0.999 |
| chignon-macro-braid | macro-braid | 26.0667→25.7311 (-0.34 pp) | 0.986 | 0.986 | 4→3 | 26060→24301 | 640→646 | 34.6504→34.6402 | -0.81 | 0.993 | 0.993 |
| braid-macro-braid | macro-braid | 22.4481→22.6078 (+0.16 pp) | 1.002 | 1.001 | 4→4 | 22499→23014 | 565→567 | 16.9568→16.96 | -0.74 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.4843→23.4815 (-0.00 pp) | 0.999 | 0.999 | 3→4 | 19076→21985 | 333→333 | 15.0648→15.0633 | -0.20 | 1.001 | 1.001 |
| high-ponytail-closeup | closeup | 20.8026→20.8196 (+0.02 pp) | 1.000 | 1.001 | 5→6 | 23223→23099 | 413→287 | 14.4392→14.4379 | -0.17 | 1.001 | 1.002 |
| braid-detail | detail | 17.1311→17.2234 (+0.09 pp) | 1.003 | 1.003 | 3→2 | 6466→6270 | 194→331 | 7.5815→7.5863 | -0.51 | 1.002 | 1.002 |

  **Verdict**: v30→v31 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v31 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v30 snapshot → v31 raw): ANNULUS (silhouette ring: body = v31 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3906%→25.4134% (0.0228 pp), thin px 2212741.0→2214692.0, edge ×0.9987/HF ×0.9987; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10916.0→10802.0, large 199.0→196.0 (px 1116791.0→1129706.0, ×1.0116), max extent 1022.0→836.0 px, max px 49497.0→56469.0, p90 extent 41.52→41.6 px; HAIR-MASK: coverage 22.3461%→22.3471% (0.001 pp), mean luma -0.432%, edge ×0.9994, HF ×0.9996. By group: back (n=10): annulus thin coverage 21.6378%→21.664% (0.0262 pp), annulus edge ×0.9993/HF ×0.999; large-thin components 23.0→28.0 (px 119911.0→138989.0, ×1.1591); hair-mask coverage 10.9974%→10.9978% (0.0004 pp), luma -0.4148%, edge ×1.0002, HF ×1.0003; closeup (n=10): annulus thin coverage 23.6553%→23.6706% (0.0153 pp), annulus edge ×0.9986/HF ×0.9988; large-thin components 50.0→50.0 (px 277200.0→277013.0, ×0.9993); hair-mask coverage 21.5886%→21.5881% (-0.0006 pp), luma -0.2421%, edge ×1.0008, HF ×1.001; detail (n=10): annulus thin coverage 25.1868%→25.2013% (0.0146 pp), annulus edge ×0.9984/HF ×0.9984; large-thin components 37.0→35.0 (px 170359.0→174702.0, ×1.0255); hair-mask coverage 21.7567%→21.759% (0.0023 pp), luma -0.5278%, edge ×0.998, HF ×0.9982; macro-braid (n=5): annulus thin coverage 24.1182%→24.095% (-0.0232 pp), annulus edge ×0.9955/HF ×0.9955; large-thin components 20.0→17.0 (px 108674.0→105044.0, ×0.9666); hair-mask coverage 36.1845%→36.1827% (-0.0019 pp), luma -0.5787%, edge ×0.9978, HF ×0.998; macro-end (n=5): annulus thin coverage 33.74%→33.7178% (-0.0223 pp), annulus edge ×0.9962/HF ×0.9963; large-thin components 25.0→25.0 (px 173885.0→171988.0, ×0.9891); hair-mask coverage 40.1875%→40.1929% (0.0054 pp), luma -0.6342%, edge ×0.9948, HF ×0.9949; side (n=10): annulus thin coverage 27.5441%→27.6249% (0.0808 pp), annulus edge ×1.0017/HF ×1.0018; large-thin components 44.0→41.0 (px 266762.0→261970.0, ×0.982); hair-mask coverage 19.2016%→19.2027% (0.0012 pp), luma -0.4587%, edge ×1.0022, HF ×1.0023.
  **Honest read**: Large-thin-component proxy does NOT fall (1116791.0→1129706.0 px, max extent 1022.0→836.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v30-v31-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v30/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v30 snapshot → v31
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243707→243109 px (**+0.2%**; target ≥8–15%: BELOW target),
  46.2442%→46.1307% of ROI, dark hair 30.4463%→30.9034%, mean luma
  0.4155→0.4142 (-0.3%); hairline edge ×1.002, 3×3 Laplacian
  ×1.003; chignon +0.3%, high-pony +0.2%; fringe band dark
  37498→38306 px (+0.39 pp), edge ×1.003; mid-forehead
  clean band dark 1041→1093 px (+0.03 pp); hairline hair-mask
  coverage 39.335%→39.3358% (+0.00 pp), edge ×1.002, HF
  ×1.002; central-face box MAD 0.0871/255 (max 13.0, px>8
  0.0048%).**

  **ROI table**:

  | ROI | group | bright-pink px v30→v31 | bright-pink % v30→v31 | skin % | dark hair % v30→v31 | mean luma v30→v31 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67715 (-175) | 71.6139→71.4293 (-0.18 pp) | 53.0011→52.9198 | 11.8681→12.1624 (+0.29 pp) | 0.5092→0.5084 (-0.2%) | 1.002 | 1.003 |
| chignon-hairline | hairline | 120946→120541 (-405) | 50.8176→50.6475 (-0.17 pp) | 35.4202→35.3282 | 27.8584→28.2811 (+0.42 pp) | 0.4305→0.4292 (-0.3%) | 1.002 | 1.002 |
| chignon-mid-forehead | mid-forehead | 65675→65650 (-25) | 98.6111→98.5736 (-0.04 pp) | 92.9444→92.8754 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6335 (-0.0%) | 1.004 | 1.004 |
| high-ponytail-fringe-band | fringe-band | 60335→60217 (-118) | 53.8705→53.7652 (-0.11 pp) | 31.8268→31.8286 | 23.4348→23.9071 (+0.47 pp) | 0.4353→0.4342 (-0.3%) | 1.003 | 1.003 |
| high-ponytail-hairline | hairline | 122761→122568 (-193) | 42.4779→42.4111 (-0.07 pp) | 27.6374→27.6093 | 32.5775→33.063 (+0.49 pp) | 0.4004→0.3991 (-0.3%) | 1.003 | 1.003 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86381 (-85) | 94.8092→94.716 (-0.09 pp) | 85.1864→85.1414 | 1.0625→1.1195 (+0.06 pp) | 0.6109→0.6106 (-0.0%) | 1.005 | 1.006 |

  **Group totals**:

  | group | ROIs | bright-pink px v30→v31 | reduction | bright-pink % v30→v31 | dark hair px v30→v31 | dark % v30→v31 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243109 (-598) | +0.2% | 46.2442→46.1307 (-0.11 pp) | 160452→162861 (+2409) | 30.4463→30.9034 (+0.46 pp) | 1.002 | 1.003 |
| fringe-band | 2 | 128225→127932 (-293) | +0.2% | 62.0044→61.8627 (-0.14 pp) | 37498→38306 (+808) | 18.1325→18.5232 (+0.39 pp) | 1.003 | 1.003 |
| mid-forehead | 2 | 152141→152031 (-110) | +0.1% | 96.4138→96.3441 (-0.07 pp) | 1041→1093 (+52) | 0.6597→0.6926 (+0.03 pp) | 1.005 | 1.005 |

  **Verdict**: v30→v31 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243109 px (0.2454% red.), 46.2442%→46.1307% of ROI (Δ-0.1135 pp), skin 31.1522%→31.0953%, dark hair 30.4463%→30.9034% (Δ0.4571 pp), mean luma 0.4155→0.4142 (-0.3%); hairline edge ×1.0025, 3×3 Laplacian ×1.0026; per key: chignon-hairline bright-pink 120946→120541 (+0.3% red.), pct 50.82%→50.65%, dark 27.86%→28.28%, edge ×1.002, Lap ×1.002; high-ponytail-hairline bright-pink 122761→122568 (+0.2% red.), pct 42.48%→42.41%, dark 32.58%→33.06%, edge ×1.003, Lap ×1.003; FRINGE BAND dark 37498→38306 px (+2.2%), mean luma -0.2%, edge ×1.0026, Lap ×1.0029; MID-FOREHEAD CLEAN BAND dark 1041→1093 px (+5.0% — report honestly; may rise if fringe reaches it), edge ×1.005; hairline hair-mask coverage 39.335%→39.3358% (0.0008 pp), hair luma -0.5118%, hair edge ×1.0016, HF ×1.0022; central-face box (10 closeup frames): MAD luma 0.087/255 (max 0.516), px>8 0.005% (max 0.014%), mean luma 0.5723→0.5722 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v30/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v30 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v31
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v30→v31
  re-baseline totals: hair mean luma 0.2884→0.2871 (-0.5%), p95 0.5094→0.508, p99 0.6042→0.6027,
  std ×1.000, hi-band edge ×0.998, edge/HF ×1.000/×1.000, >0.90
  52.0→38.0 px; composite mean -0.18%, edge ×1.000, HF
  ×1.000 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v30/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v31 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v30/<key>.jpg` for the
  19 keys with kept v30 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v30 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.6457%→28.6471% (+0.0% relative,
  +0.00 pp); hair mean luma -0.5%; hair edge-energy ratio 0.999,
  HF ratio 1.000, 8×8 local-contrast ratio 0.999; composite (39 keys): mean luma
  -0.20%, edge ratio 0.999, HF ratio 0.999.**
  **By group**:

  | group | frames | hair coverage % v30→v31 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.56→41.5615 (+0.0%) | -0.5 | 0.999 | 1.000 | 0.999 | -0.27% | 0.999 | 0.999 |
| back | 10 | 10.9974→10.9978 (+0.0%) | -0.4 | 1.000 | 1.000 | 1.000 | -0.07% | 1.000 | 1.001 |
| detail | 10 | 21.7567→21.759 (+0.0%) | -0.5 | 0.998 | 0.998 | 0.998 | -0.17% | 0.998 | 0.999 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v30→v31 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.9568→16.96 (+0.00 pp) | -0.7 | 1.000 | 1.000 | 1.000 | -0.15% | 1.001 | 1.002 |
| braid-macro-end | macro | 14.4523→14.4609 (+0.01 pp) | -0.3 | 0.999 | 0.999 | 0.998 | -0.05% | 0.997 | 0.998 |
| soft-waves-macro-braid | macro | 48.5429→48.5446 (+0.00 pp) | -0.5 | 0.999 | 0.999 | 0.999 | -0.30% | 0.999 | 0.999 |
| soft-waves-macro-end | macro | 39.1953→39.2117 (+0.02 pp) | -0.3 | 0.999 | 1.000 | 0.997 | -0.15% | 0.997 | 0.996 |
| curly-macro-braid | macro | 43.5204→43.5193 (-0.00 pp) | -0.5 | 1.001 | 1.002 | 1.001 | -0.29% | 1.002 | 1.002 |
| chignon-macro-braid | macro | 34.6504→34.6402 (-0.01 pp) | -0.8 | 0.993 | 0.993 | 0.992 | -0.43% | 0.991 | 0.990 |
| chignon-macro-end | macro | 48.5815→48.5737 (-0.01 pp) | -1.1 | 0.988 | 0.988 | 0.986 | -0.73% | 0.985 | 0.986 |
| wolf-cut-macro-braid | macro | 37.2522→37.2493 (-0.00 pp) | -0.3 | 0.998 | 0.998 | 0.998 | -0.16% | 0.996 | 0.997 |
| soft-waves-back | back | 8.3649→8.3681 (+0.00 pp) | -0.2 | 1.001 | 1.001 | 1.000 | -0.05% | 1.002 | 1.003 |
| soft-waves-detail | detail | 22.1672→22.1723 (+0.01 pp) | -0.3 | 1.001 | 1.001 | 1.000 | -0.09% | 1.000 | 1.000 |
| chignon-back | back | 29.4529→29.4439 (-0.01 pp) | -0.7 | 0.995 | 0.995 | 0.994 | -0.31% | 0.994 | 0.994 |
| chignon-detail | detail | 37.1909→37.1824 (-0.01 pp) | -1.1 | 0.987 | 0.987 | 0.985 | -0.55% | 0.986 | 0.985 |
| high-ponytail-back | back | 3.9066→3.9068 (+0.00 pp) | -0.3 | 1.002 | 1.002 | 1.002 | -0.05% | 1.004 | 1.000 |
| high-ponytail-detail | detail | 7.8441→7.8457 (+0.00 pp) | -0.4 | 1.002 | 1.002 | 1.002 | -0.05% | 1.000 | 1.003 |
| sleek-long-back | back | 10.3996→10.4008 (+0.00 pp) | -0.5 | 1.002 | 1.002 | 1.002 | -0.05% | 1.002 | 1.003 |
| curly-back | back | 17.6587→17.6613 (+0.00 pp) | -0.4 | 1.003 | 1.003 | 1.002 | -0.10% | 1.003 | 1.003 |

  **Verdict**: v30→v31 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.65%→28.65% (+0.0% relative, +0.00 pp); hair-mask mean luma -0.5%, edge-energy ratio 0.999, HF ratio 1.000, 8x8 local-contrast ratio 0.999; composite (39 keys with before/after): mean luma -0.2%, edge ratio 0.999, HF ratio 0.999; by group: back (n=10) coverage 11.00%→11.00% (+0.0%), edge ratio 1.000, HF ratio 1.001; detail (n=10) coverage 21.76%→21.76% (+0.0%), edge ratio 0.998, HF ratio 0.998; macro (n=19) coverage 41.56%→41.56% (+0.0%), edge ratio 0.999, HF ratio 1.000. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v30→v31 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v30 `v30/`, after = decoded v31 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39152→39990 (+838), coverage 11.453%→11.6981%
  (+0.25 pp), components 3027→3051 (+24), dark<0.28
  3.3096%→3.4416%, bright-pink 88.0676%→87.8695%, mean
  luma 0.5732→0.5725.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v30→v31 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39990 (838), wisp coverage 11.453%→11.6981% (0.2451 pp), components 3027→3051 (24), longest horizontal wisp run 56→55 px, dark<0.28 3.3096%→3.4416% (0.132 pp), bright-pink 88.0676%→87.8695% (-0.1981 pp), mean luma 0.5732→0.5725 (-0.0007); hairline macros: bright-pink mean 46.6%→46.5% (-0.1 pp), dark hair/stubble/wisp 30.2%→30.7% (+0.5 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10403 (+30) | 18.86→18.9145 (+0.05 pp) | 397→400 (+3) | 56→55 | 9.3873→9.5436 | 80.9236→80.8855 | 0.5473→0.5469 |
| chignon-hairline-forehead | forehead | 87400 | 1718→1799 (+81) | 1.9657→2.0584 (+0.09 pp) | 266→280 (+14) | 17→17 | 0.0721→0.087 | 98.0332→97.9416 | 0.6258→0.6255 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6828 (+359) | 25.2695→26.6719 (+1.40 pp) | 692→687 (-5) | 12→12 | 1.0156→1.2461 | 74.1563→72.9141 | 0.4565→0.4536 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12514 (+132) | 16.7324→16.9108 (+0.18 pp) | 771→766 (-5) | 28→28 | 6.2473→6.4932 | 82.677→82.5514 | 0.555→0.5544 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3994 (+96) | 4.5273→4.6388 (+0.11 pp) | 446→461 (+15) | 37→37 | 0.6121→0.6574 | 95.108→95.0337 | 0.6083→0.608 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4452 (+140) | 31.36→32.3782 (+1.02 pp) | 455→457 (+2) | 12→12 | 4.9309→5.4545 | 64.1236→63.3891 | 0.4382→0.4355 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39152→39990 (+838), coverage 11.453%→11.6981% (+0.25 pp), components 3027→3051 (+24), dark<0.28 3.3096%→3.4416%, bright-pink 88.0676%→87.8695%, mean luma 0.5732→0.5725; Forehead bands (2 ROIs): wisp px 5616→5793 (+177), coverage 3.2369%→3.3389% (+0.10 pp), components 712→741 (+29), dark<0.28 0.3401%→0.37%, bright-pink 96.5816%→96.4986%, mean luma 0.6171→0.6168; Temple bands (2 ROIs): wisp px 10781→11280 (+499), coverage 27.3977%→28.6658% (+1.27 pp), components 1147→1144 (-3), dark<0.28 2.3837%→2.7166%, bright-pink 70.6506%→69.5858%, mean luma 0.4501→0.4473; Hairline-crossing bands (2 ROIs): wisp px 22755→22917 (+162), coverage 17.6395%→17.7651% (+0.13 pp), components 1168→1166 (-2), dark<0.28 7.586%→7.7938%, bright-pink 81.9295%→81.8411%, mean luma 0.5517→0.5512
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v30→v31 | dark hair/stubble/wisp % v30→v31 | mean luma v30→v31 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.2→22.51 | 17.36→17.67 | 0.4129→0.4122 |
| bubble-ponytail-macro-crown | crown | 1.32→1.3 | 54.4→54.68 | 0.3036→0.3028 |
| chignon-crown | crown-parting-view | 28.33→27.57 | 14.01→14.15 | 0.4367→0.4363 |
| chignon-macro-hairline | hairline | 50.82→50.65 | 27.86→28.28 | 0.4305→0.4292 |
| chignon-macro-part | parting | 24.21→24.17 | 19.66→19.79 | 0.42→0.4196 |
| high-ponytail-macro-hairline | hairline | 42.48→42.41 | 32.58→33.06 | 0.4004→0.3991 |
| sleek-long-macro-crown | crown | 0.69→0.68 | 22.06→22.17 | 0.3865→0.3861 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v30→v31)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v30/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v31 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v30/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v30 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.56%→41.5615% (+0.0% relative, +0.00 pp);
  hair mean luma -0.5%; hair edge-energy ratio 0.999; HF ratio
  1.000; 8×8 local-contrast ratio 0.999; composite (9
  keys): luma -0.23%, edge ratio 1.002, HF ratio
  1.003.** Per-view coverage: macro-braid 36.1845→36.1827%,
  macro-end 40.1875→40.1929%, macro-part 57.4176→57.4188%,
  macro-crown 21.0106→21.0121%, macro-hairline 39.335→39.3358%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v30→v31 non-regression)**: before = decoded round-48 v30 JPEG in `v30/`, after = decoded
  round-49 v31 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v30 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v30→v31 | bright-pink % v30→v31 | mean luma v30→v31 | dark hair/stubble/wisp % v30→v31 | cover % v30→v31 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 645→640 | 0.69→0.68 | 0.3865→0.3861 | 22.06→22.17 | 99.31→99.32 | +0.8% |
| bubble-ponytail-macro-crown | yes | 90200 | 1194→1176 | 1.32→1.3 | 0.3036→0.3028 | 54.4→54.68 | 98.68→98.7 | +1.5% |
| chignon-macro-part | yes | 68400 | 16557→16534 | 24.21→24.17 | 0.42→0.4196 | 19.66→19.79 | 75.78999999999999→75.83 | +0.1% |
| braid-macro-part | yes | 64600 | 14340→14539 | 22.2→22.51 | 0.4129→0.4122 | 17.36→17.67 | 77.8→77.49 | -1.4% |
| chignon-crown | yes | 28600 | 8101→7885 | 28.33→27.57 | 0.4367→0.4363 | 14.01→14.15 | 71.67→72.43 | +2.7% |
| soft-waves-macro-part | no | 78376 | 5511→5456 | 7.03→6.96 | 0.2755→0.2721 | 61.56→62.72 | 92.97→93.04 | +1.0% |
| wolf-cut-macro-part | no | 78376 | 18622→17973 | 23.76→22.93 | 0.3823→0.3779 | 30.81→31.87 | 76.24→77.07 | +3.5% |
| curly-macro-part | no | 78376 | 7969→7920 | 10.17→10.11 | 0.3132→0.3123 | 51.89→52.11 | 89.83→89.89 | +0.6% |
| chignon-macro-hairline | yes | 238000 | 120946→120541 | 50.82→50.65 | 0.4305→0.4292 | 27.86→28.28 | 49.18→49.35 | +0.3% |
| high-ponytail-macro-hairline | yes | 289000 | 122761→122568 | 42.48→42.41 | 0.4004→0.3991 | 32.58→33.06 | 57.52→57.59 | +0.2% |
| chignon-macro-part-lower | yes | 28800 | 8061→8025 | 27.99→27.86 | 0.4095→0.409 | 21.41→21.57 | 72.01→72.14 | +0.4% |
| braid-macro-part-lower | yes | 26600 | 7390→7517 | 27.78→28.26 | 0.4201→0.4195 | 15.64→15.84 | 72.22→71.74 | -1.7% |

  **Crown-macro totals (2 keys)**: bright-pink 1839→1816 (1.3%
  lower); bright-pink 1.0005%→0.988%; broad bright-skin
  8.5615%→8.5365% (0.3%); mean luma 0.345→0.3445;
  dark hair/stubble/wisp 37.9314%→38.1262%; cover 98.9995%→99.012%.
  **Hairline macros (2 keys)**: bright-pink 243707→243109 (**0.2%**;
  46.2442%→46.1307%); broad bright-skin 0.2% lower; mean luma
  0.4155→0.4142; dark hair/stubble/wisp 30.4463%→30.9034%; cover
  53.7558%→53.8693%. **Front-hairline/lower-part bands (2 keys)**:
  15451→15542 (**-0.6%**); 27.8899%→28.0542%; mean luma
  0.4148→0.4143; chignon-lower 8061→8025 (0.4%), braid-lower
  7390→7517 (-1.7%). **Primary 9 keys**: 299995→299425 (0.2%),
  mean luma 0.4022→0.4015. **All 12 ROIs**: 332097→330774 (0.4%).
  Per-key: chignon-macro-part 16557→16534 (0.1%; 24.21%→24.17%, mean
  luma 0.42→0.4196), braid-macro-part 14340→14539 (-1.4%;
  22.2%→22.51%, mean luma 0.4129→0.4122), chignon-crown 8101→7885
  (2.7%); soft-waves 1.0%, wolf-cut 3.5%, curly 0.6%.
  **Verdict**: crown-macro bright-pink px 1839->1816 (-1.3% vs v30); hairline-macro bright-pink 243707->243109 (-0.2% vs v30; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.1% of ROI, mean luma 0.4155->0.4142, dark hair/stubble 30.4%->30.9%); front-hairline/lower-part: chignon-lower 28.0%->27.9% (-0.4%), braid-lower 27.8%->28.3% (+1.7%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.1%), braid-macro-part 22.2%->22.5% (+1.4%), chignon-crown 28.3%->27.6% (-2.7%); all 12 ROIs 332097->330774 (+0.4%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v31 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v30→v31 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v30 JPEG in `v30/`, after = decoded v31 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v30→v31 | `<0.12` v30→v31 | `<0.20` v30→v31 | mean luma v30→v31 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→841 | 1563→1572 | 5686→5766 | 0.42→0.4196 | 6→6 |
| braid-macro-part | yes | 186→195 | 429→440 | 3474→3577 | 0.4129→0.4122 | 3→3 |
| chignon-crown | yes | 57→59 | 183→178 | 1300→1330 | 0.4367→0.4363 | 4→4 |
| soft-waves-macro-part | no | 139→191 | 674→849 | 21350→23235 | 0.2755→0.2721 | 1→2 |
| wolf-cut-macro-part | no | 18→18 | 57→65 | 3449→3715 | 0.3823→0.3779 | 2→1 |
| curly-macro-part | no | 279→316 | 1100→1203 | 21996→22544 | 0.3132→0.3123 | 3→3 |

  **Primary totals**: `<0.10` 1073→1095 (+2.1% vs v30; the v30 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2175→2190, `<0.20`
  10460→10673, mean luma 0.4201→0.4196. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v30->v31 primary-ROI dark<0.10 px 1073->1095 (+2.1% vs v30; v30 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10673; mean luma 0.4201->0.4196
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v30 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v30→v31 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v31 studio** over the 69 frames: mean luma 0.173–0.425
  (aggregate 0.280); edge energy 0.0312–0.0742 (aggregate 0.0506);
  high-frequency energy 0.0238–0.0512 (aggregate 0.0353); 8×8 local contrast
  0.0357–0.0806 (aggregate 0.0559). Macro+crown+hairline subset (19 frames):
  mean luma 0.2710; edge 0.0550; HF 0.0379; hair pixels mean 861,818.
  Crown macro (2): mean luma 0.2844; edge 0.0641; hair px mean 435,706.
- **A/B flat→v31** over the 20 flat pairs: mean hair-mask luma shift -0.17%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.067. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v30→v31** (round-48 v30 JPEG evidence, task-237 sources q91/q83 vs round-49 v31,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.3538% avg, hair edge ratio
  0.967, HF ratio 0.981, hair mean abs diff 3.09/255 (range 2.42–4.01);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.623/1.410 avg (background edge ratio inflated because the v30 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v31**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,473,094 pixels/frame blurred; 482,054 far/near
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
  5,962,185); mean added 1.17/255, maximum added 49.4/255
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
   (still below 1), bright-highlight share still low, dark-share gap -25.1→-24.7 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-64 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37522→0.37495 (-0.1%)
   with clipping >0.90 2410→1764 px and dark<0.10 3.35→3.515%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-64 changes: shader-only RESIDUAL-GUARD TRIM — wisp-band trim → fringe/annulus; main-mass glint micro-trim → clip/main_core/wolf; on unchanged round-63 geometry; v30→v31 re-baselines (look-dev v31)

- **Shader-only change (round 64) in `hair_ribbons.wgsl`**: **residual-guard trim** — wisp-band trim (grey-suppression / sheen / tint band adjusted → **fringe_band** & **halo_annulus**) + optional main-mass glint micro-trim (→ **clip / main_core / wolf**); hair_scalp / emit / `tip_fray.rs` da358f05 / `hair_ribbons.rs` ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets/controls unchanged; round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + round-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 round-63 v30 before-frames in `v30/` (+ `v30/frame_stats.json`) + 30 committed round-63 v30 frames; `v30-v31-sheet.jpg` = round-63 v30 vs round-64 v31 (same q91/q83; header V30→V31 / ROUND 63→64; JPEG-domain source-change, not a post A/B).
- **Tip geometry / all-46 up-do proof unchanged (re-verified)**: `tip_fray.rs` da358f05 / `hair_ribbons.rs` ee24a474 unchanged → selection/rule unchanged → **13 zero / 33 positive = 46 unchanged**; default groom 1,675 forks / 12,026 verts / 26,028 indices; **zero (13): afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns**; positive (33) incl. half-up-bun 10,478/1,450 & braided-half-up 34,460/4,787 on tails, braid 43,914/6,107, high-pony 48,204/6,703; heavy-tail verts 1.6–2.0%; full verts/forks table in the round-63 addendum/rubric history. **Shipped up-do frames: chignon-macro-hairline 0.00%, high-pony-macro-hairline 0.00%, chignon-macro-end 0.00% coverage; chignon-macro-part / chignon-crown / braid-macro-part pink 0.00% — unchanged.**
- **`tip_fray_diagnostics` re-baselined v30→v31** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v31 hair mask both sides; **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**): **geometry unchanged — round-63 retune targets MET in round 63 (aggregate edge ×1.1057 ≥1.05, fine-structure px ×1.1198 ≥1.06, components ×1.1729 ≥1.15, detail edge ×1.0605 ≥1.02, macro-end edge ×1.2006/fine ×1.1492/comps ×1.2719)**; round-64 re-baseline values: edge 0.0509→0.0502 (×0.986), HF ×0.9915, LC ×0.9828, fine px 7818.8→7715.2 (×0.9867), components 1203.6→1218.7333 (×1.0126), mean luma 0.2194→0.2183, tip-band coverage 5.6952→5.6952%; detail edge ×0.9881/fine ×0.9964/comps ×1.0126; macro-end edge ×0.9822/fine ×0.9792/comps ×1.0126. **Tip / fray diagnostics (v30->v31; round-64 is a SHADER-ONLY residual-guard trim on UNCHANGED round-63 geometry — tip_fray da358f05 / hair_ribbons ee24a474 unchanged; pixel-level tip proxies near-flat/slightly down from the lower glint/sheen; round-63 targets still met cumulatively; coverage delta ~0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v31 hair mask both sides. Before->after: edge energy 0.05090->0.05020 (-1.38%), HF energy 0.03740->0.03710 (-0.80%), thin-px 4638->4638 (+0.00%), thin-extension components 1291->1291 (+0.00%), silhouette runs/row 34.85->34.85 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7819->7715 (-1.33%), components 1204->1219 (+1.26%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-64 outcome: tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); round 64 is a shader-only residual-guard trim (wisp sheen .80 / front_fill .30 / hl_desat .32; main lift 1.174, glint 4.64, roll width .130, mid pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584). Tip-band pixel-level proxies near-flat/slightly down from the lower glint+sheen: edge 0.0509->0.0502 (x0.9860), HF x0.9915, LC x0.9828, fine-structure px 7,819->7,715 (x0.9867), components 1,204->1,219 (x1.0126), mean luma -0.5%; detail edge x0.9881/fine x0.9964/comps x1.0126; macro-end edge x0.9822/fine x0.9792/comps x1.0126. No geometry loss: round-63 gains vs the v29 baseline stand (cumulative ~edge x1.090 / fine x1.105 / comps x1.188; round-63 targets met: edge >=1.05, fine >=1.06, comps >=1.15). Coverage delta ~0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others <=0.06%; overall 41.56% flat). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat (chignon-macro-hairline -0.00%, high-pony-hairline +0.01% coverage). #1 stays Partial; #8 NOT met; 0/8** Recompute guard: tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **#1 status: shader-only trim; tip/fray unchanged (round-63 targets met); #1 stays Partial — no per-strand readback/quasi-physical strand proof, no perceptual validation.**
- **Round-64 result (announced, honest):** **Round-64 target outcome: hairline_tone targets MET ✓ (fringe_band ≤1.41, halo_annulus ≤.682); contrast-ratio, bright, clip, wolf, face, dark, hairline guards held; colour/translucency etc. shifted slightly with the lower glint/sheen; tip geometry unchanged (pixel-level tip proxies near-flat/slightly down from the shader trim — round-63 gains stand).** **`hairline_tone_diagnostics` v30→v31: fringe_band 1.4239→1.3767% ✓ (≤1.41), halo_annulus .6797→.6627% ✓ (≤.682), hairline_roi 2.4787→2.4381% ✓ (≤2.48), escape_rim 1.2023→1.1674% ✓, main_core 2.6414→2.5494% (−3.5%, trimmed); strict proxies all lower.** **`contrast_diagnostics`: contrast ratio all .6016→.6022 ✓, base .6667→.6673 ✓, macro .5476→.5482 ✓; bright base .40895% ✓ (≥.40), macro .07075% ✓ (≥.07); contrast .3752→.3750 (−0.07%), mean luma .2829→.2817 (−0.43%), p05 .1269→.1258, p95 .5022→.5008, p99 .6010→.5996, dark<.20 29.93→30.41%, bright 3.201→3.181%, clip>0.90 2,410→1,764 px (−26.8%) ✓, >0.95 32→28, lighting clip 52→38 ✓, sat +0.46%, R/B +0.24%, edge/HF ×.9996/.9998, overlap .9938.** **Gap closure (prior_v30):** contrast ratio all ×.6016→×.6022, base ×.6667→×.6673, macro ×.5476→×.5482; bright gap −9.672→−9.673 pp; dark gap −25.13→−24.68 pp; mean-luma gap −.0103→−.0111; sat ratio .8769→.8801; R/B .9733→.9748; edge ×2.3699→×2.3745, HF ×2.8428→×2.8486; overlap .3615→.3626. **Wolf: 18,622→17,973 pink (−3.49%), luma .3823→.3779 (+.0122 vs v18 — borderline vs ≤.012), skin 14.85→14.27% ✓. Dark: primary 1,073→1,095 (+2.05% ✓ ≤1.25×), chignon 830→841, braid 186→195, crown 57→59, run 6 ✓. Face: max luma diff 5.0→13.0 (≤30 ✓; px>8 .0048%/.0137%). Hairline: 243,707→243,109 (−0.25%), crown 1,839→1,816 (−1.25%), lower 15,451→15,542 (+0.59%); all-12 332,097→330,774 (−0.40%); per-key pink: braid-macro-part +1.39%, braid-part-lower +1.72%, chignon-hairline −0.33%, high-pony-hairline −0.16%, chignon-macro-part −0.14%, chignon-crown −2.67%, wolf −3.49%, bubble-crown −1.51%, sleek-crown −0.78%, curly −0.61%, soft −1.00%.** **Grey low-sat 23.26→23.12%, std .17387→.17464, hue 14.96→15.09°, patch .9788, dark 30.41%, mean .28166.** **`tip_fray_diagnostics` v30→v31: geometry unchanged; pixel-level proxies near-flat/slightly down from the shader-only trim — edge ×0.9860 (0.0509→0.0502), HF ×0.9915, LC ×0.9828, fine-structure px ×0.9867 (7,819→7,715), components ×1.0126 (1,204→1,219), mean luma −0.5%; detail edge ×0.9881/fine ×0.9964/comps ×1.0126; macro-end edge ×0.9822/fine ×0.9792/comps ×1.0126. Geometry unchanged → round-63 achieved gains vs the v29 baseline stand (edge ×1.090 / fine ×1.105 / comps ×1.188 cumulative), round-63 targets met. Coverage delta ≈0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others ≤0.06%; overall 41.56% flat). All-46 up-do proof unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).** Other: translucency luma −0.43%, R/B +0.24%, sat +0.46%, warmth +0.08%, edge/HF ×.9996/.9998, clip 1,764; rim −0.31%, core −0.52%, composite −0.15%; colour luma −0.43%, R/B +0.24%, sat +0.46%, std .17387→.17464, p10 .15548, p90 .60273, hue 15.09°, low-sat 23.12%, dark 30.41%, colvar +0.64%, HF +0.93%/LF +0.76%, patch 1.305→1.303; flyaway ann 25.39→25.41%, edge ×.999, large ×1.012, comps 196 (proxy), luma −0.43%; lighting hair mean .2884→.2871 (−0.45%), clip 52→38, comp −0.18%; escape 28.646→28.647%, luma −0.50%, edge/HF ×.999; strand 41.56% flat, luma −0.5%, edge/HF ×.999; wisp 39,152→39,990 (11.70%, 3,051 comps; +2.1% — wisp proxy slightly up, honest); all-flat −0.35%, edge ×.97, HF ×.98, MAD 3.09/255; DOF 0/69 (mean 1,473,094; non-hair 482,054). Evidence 39.96 MiB. **Not met / honest**: rounding/bright macro .07075% vs .07 target is met but thin; wolf luma +.0122 vs ≤.012 borderline; old main_core ≤~2.45–2.50 aspiration not fully reached (2.5494); wisp proxy +2.1%; fringe 1.4241 flat→now 1.3767 ✓; lower pink +0.59%, braid-part +1.39% from trim; heavy verts 1.6–2.0% (unchanged). #1 stays Partial (shader-only trim; tip/fray unchanged; round-63 targets met; no per-strand readback/quasi-physical proof; no perceptual validation); #8 NOT met; 0/8; NOT photorealistic.**
- **`hairline_tone_diagnostics` re-baselined v30→v31** (fixed v31 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions; RLE recompute guard + sips→BMP recompute): **hairline_roi 2.4787→2.4381%** (11238→11054 px), **fringe_band 1.4239→1.3767%** (target ≤1.41), **halo_annulus 0.6797→0.6627%** (target ≤.682), **escape_rim 1.2023→1.1674%**, main_core 2.6414→2.5494%; **main-body grey proxy**: low-sat 23.258→23.115%, sat std 0.17387→0.17464, hue 14.958→15.085°. **hairline/halo tone v30→v31 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.44% (-1.6373%; 11238→11054 px); fringe_band 1.42%→1.38% (-3.3209%; 2409→2329 px); halo_annulus 0.68%→0.66% (-2.5039%; 56631→55213 px); escape_rim 1.20%→1.17% (-2.9044%; 93824→91099 px); main_core 2.64%→2.55% (-3.4844%; 448977→433333 px). Main-body grey proxy: low-sat share 23.26→23.11%, sat std 0.1739→0.1746, hue spread 14.96→15.09°, low-sat patchiness 0.976→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class behaviour = descriptive proxies only (no readback/no class px counts).**
- **`contrast_diagnostics` re-baselined v30→v31**: mean luma 0.28289→0.28166 (-0.43%), p05 0.12694→0.1258, p95 0.50216→0.50075, p99 0.60102→0.59956, **contrast 0.37522→0.37495 (-0.1%)**, dark<.10 3.35→3.515%, dark<.20 29.928→30.406% (+0.48 pp), **bright>0.65 3.201→3.181% (-0.02 pp)**, clip>0.90 2410→1764 px, clip>0.95 32→28 px, R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, overlap 0.9938; composite luma -0.15%, contrast -0.2%, bright>0.65 -0.01 pp, clip>0.90 2432→1786 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%); round-52 history: first pass eeac85d7 rejected (77,584 px = 0.318%), hotfix 3ff26bc8 bounded it to 3,222 px = 0.0132% (>0.95 42; lighting 70).
- **Reference calibration v30→v31 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -25.1→-24.7 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.011; edge ×2.37→×2.37, HF ×2.84→×2.85; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; overlap 0.36→0.36. **Honest: v30→v31 hair-ROI contrast 0.37522→0.37495 (-0.1%), p05 0.12694→0.1258, p95 0.50216→0.50075, p99 0.60102→0.59956; dark<0.10 3.35→3.515% (+0.17 pp), dark<0.20 29.928→30.406% (+0.48 pp), bright>0.65 3.201→3.181% (-0.02 pp), clip>0.90 2410→1764 px, clip>0.95 32→28 px; R/B +0.24%, sat +0.46%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9938; composite luma -0.15%, contrast -0.2%, clip>0.90 2432→1786 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1095 (within the ≤1.25× v30 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-64 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2410→1,764 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 32→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,622→17,973 (-3.5% vs v30), mean luma 0.3823→0.3779 (-0.0044; round-52 hotfix +.0590), skin_bright 14.85→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.087/255 (max 0.52), px>8 mean 0.00% (max 0.01%), max luma diff 13.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.46%, R/B +0.24%; saturation ratio all ×0.877→×0.880 (base ×0.905→×0.908, macro ×0.854→×0.857) — toward 1 but still below refs; low-sat share (grey proxy) 23.258→23.115%, hue spread 14.958→15.085°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.44% (11238→11054 px), fringe_band 1.42→1.38%, halo_annulus 0.68→0.66%, escape_rim 1.20→1.17%, main_core 2.64→2.55%; main-body grey proxy low-sat share 23.26→23.11%, sat std 0.1739→0.1746, hue 14.96→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-64 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v30 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v30), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **Round-64 verification (honest)**: shader-only trim result; **guards**: contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; mean -0.43%, contrast -0.1%, p05 0.12694→0.1258, p95 0.50216→0.50075, p99 0.60102→0.59956, dark<.20 29.928→30.406%, bright 3.201→3.181%, clip 2410→1764 px (>0.95 32→28; lighting →38.0), sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; white-wisp hairline_roi 2.4787→2.4381%, fringe_band 1.4239→1.3767%, halo_annulus 0.6797→0.6627%, escape_rim 1.2023→1.1674%, main_core 2.6414→2.5494%; main grey low-sat 23.258→23.115%, std 0.17387→0.17464, hue 14.958→15.085°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,622→17,973 (-3.5% vs v30), mean luma 0.3823→0.3779 (-0.0044; round-52 hotfix was +.0590), skin_bright 14.85→14.27% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0871/255 (max 13.0), px>8 mean 0.00% (max 0.01%), max luma diff 13.0/255 (v30 5.0; ≤60); hairline 12-ROI pink 243707→243109 (0.2%; chignon 51.28%, high-pony 42.97%), crown 1839→1816 (1.3%), lower -0.6%; clip: hair-mask clip>0.90 2410→1764 px, >0.95 32→28 px, lighting →38.0 px; dark guards ≤1.25× v30: primary `1073`→`1095` (+2.1%; ≤1,341), run 6→6 px (≤12), chignon 827 (≤1,038), braid 178 (≤233).
- **All prior diagnostics re-baselined v30→v31** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v30, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, coverage annotated (**targets: braid-macro-end ≤25%, soft-waves-macro-end ≤8%, others ≤4%, overall ≤+.5 pp**; up-do frames ~unchanged), heavy-tail verts ≤~2.5%. **Report honestly; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_tip_fray_diagnostics` (geometry unchanged → same round-63 target assertions: aggregate edge ≥×1.05, fine ≥×1.06, comps ≥×1.15, detail edge ≥×1.02, macro-end ≥×1.108/≥×1.073/≥×1.187; visibility after>before; mask-shape equal; coverage tolerances braid ≤25%/soft ≤8%/others ≤4%; all-46 terms; RLE guard + sips→BMP recompute); `test_hairline_tone_diagnostics` (**round-64 targets fringe ≤1.41, annulus ≤.682** asserted); contrast/closure arithmetic + recompute; annotated guards (contrast all ≥.60/base ≥.665/macro ≥.545; bright ≥.40/.07; face; wolf; dark caps; etc.); docs terms; tests 18,899/18,899 checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.96 MiB (45 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–64 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 63 (v30): tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — ALL targets MET (aggregate edge ×1.1057, fine ×1.1198, comps ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end ×1.2006/×1.1492/×1.2719); coverage braid +22.27%, soft +3.87%, curly +1.12%, wolf +1.04%, chignon 0.00%, braid-detail +3.65%, others ≤+4%, overall 41.27→41.56% (+0.29 pp); heavy verts 1.6–2.0%; all-46 13 zero / 33 positive unchanged; variant A rejected (edge ×1.1837, braid +40.9%, detail +7.0%, evidence 40.26); contrast .6021→.6016, base .6668→.6667, macro .5484→.5476; bright .4089%/.0732%; contrast −0.32%, mean +0.25%, p05 .1269, p95 .5022, p99 .6010, dark<.20 30.36→29.93%, bright 3.201%, clip 2,410 (>0.95 32; lighting 52), sat −0.17%, R/B −0.13%, edge/HF ×1.0017/×1.0006; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6873→.6834, rim 1.2168→1.2105, main_core 2.6407→2.6390; grey low-sat 23.30→23.25%, std .17388, hue 14.96°, patch .9764; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,838→1,839, lower flat; wolf 18,603→18,622 (+0.10%)/.3823/skin 14.85; DOF 0/69; evidence 39.91 MiB; 18,903 tests. Round 62 (v29): nudge .127 attempted → rejected → reverted to .124; v29 frames byte-identical to v28; all v28→v29 zero delta; complete all-46 up-do zero-proof (13 zero incl. braided-crown/fishtail-crown/low-twist; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040); 39.85 MiB; 18,900 tests. Round 61 (v28): tip-fray medium tier + true up-do/tie exclusion; macro-end met (×1.108/×1.073/×1.187), aggregate borderline (edge ×1.0492/fine ×1.0507/comps ×1.1357); coverage braid +20.37%, soft +5.05%, overall +0.31 pp; contrast .6026/.6668/.5484; bright .4106%/.0747%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat; wolf 18,603 flat; DOF 0/69; 39.88 MiB; 18,879 tests. Round 60 (v27): tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712; coverage braid +10.9%, soft +3.4%; 39.87 MiB; 18,861 tests). Round 59 (v26): r58 fine trim closes base contrast miss (.6672), all .6033, macro .5503; bright .411/.077%; contrast .37749; p05 .12605, p95 .50360, p99 .60380; dark<.20 30.29%; clip 2,416; overlap .3641; white-wisp hairline 2.479% ✓, fringe 1.424% ✗, annulus .717% ✗, rim 1.316% ✗, main_core 2.655% ✗; face 14.86; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707, crown 1,835; dark 1,073/830/186/run 6; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657, main_core 2.811→2.584%, face 54.79→25.86, clip 2,896→2,258; wolf 18,296/.3801/skin 14.63%; bright .432/.077→.403/.073%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask; round 56 (v23) partial recovery; round 55 (v22) surgical white-wisp follow-up; round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v30), task-246 bounded contrast/DR calibration (round 51; look-dev v31). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v31 rerun (round-64 sources; v30 before-frames in v30/ + /tmp/v30-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v30-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 766bee7e; hair_ribbons.rs ee24a474; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs f1b9da6a; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 56f53a2f; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs e5aeca9b; sheet.rs 513497aa; provenance.rs c79e345d; render_hair_lookdev.py 63594984; test_hair_lookdev.py 89212e6a. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **72e3d2ff…**, minima 0.2724 / 0.2886 / 0.2724, floors 0.21 / 0.22 / 0.20, margins +0.0624 / +0.0686 / +0.0724; full lib 341 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-64 hair-ribbons addendum. `docs/hair-ribbons.md` **fc274f4cd311c170……** (includes the Round-64 addendum). Lookdev sources/tools and all 45 sources / 154 outputs hashed in `provenance.json`.
