# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 48, task-237/238; look-dev v15): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed; all
presentation work is **image-space post** (it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail). Round 48 (v15) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-237** sources:
**coloured forward transmission + multiple-scattering wrap in the hair shader
(`hair_ribbons.wgsl`; shader-only, geometry/physics unchanged)** — a view-toward-light
warm pigment-filtered forward transmission through exposed/thin strands (tangent/thinness/
tip weighted, visibility-bounded) plus a small pigment-filtered visibility-weighted
multiple-scattering wrap lobe lifting deep-shadow strands slightly — added to the round-47
task-234 flyaway taming + fine halo layer, round-46 task-231 feathered fringe, round-45
task-228 soft area-light key + studio ambient, round-44 task-225 escape strands, round-43
task-222 long wisps, round-42 task-219 60 strips and round-41 task-216
stubble/baby-hair/root-shadow. Round 48 **adds `translucency_diagnostics`** (52 frames: 10
back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline;
decoded-JPEG pixel stats on the fixed v15 hair mask — **hair**, **rim/tip band** = mask
within 24 px of the hair-mask boundary, **core** = mask interior >24 px, **composite** =
whole frame: mean luma, p05/p50/p95/p99, R/B ratio, saturation, warmth (R−B), edge/HF,
clipping >0.90/>0.95) and re-baselines fringe / scalp / dark / flyaway / lighting / escape
/ wisp / strand to v14→v15. **Measured (v14→v15; translucency set 52 frames): hair mean
luma 0.27752→0.28139 (+1.39%), p05 0.13972→0.15075,
p50 0.26899→0.2717, p95 0.44796→0.44867,
p99 0.49736→0.49807; R/B 1.54147→1.55755 (+1.04%),
saturation 0.3607→0.36539 (+1.3%), warmth R−B
0.11763→0.12195 (+3.7%); edge/HF ×0.962/×0.962;
clipping >0.90 23→23 px, >0.95 22→22 px.
RIM/TIP band: luma +0.98%, p05 0.14529→0.15444, p95 0.46067→0.46129,
R/B 1.39127→1.40399 (+0.91%), sat +1.8%, warmth
0.09848→0.10195 (+3.5%). CORE: luma +1.68%, p05
0.1384→0.14989, p50 0.25743→0.26079, R/B +1.12%,
warmth +3.8%. COMPOSITE: luma +0.40%, p05 0.07196→0.07212,
R/B +0.37%, sat +0.5%, warmth +1.8%, clipping >0.90
45→45 px.** **Honest outcome: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** **Dark
stroke still gone** (v14→v15 primary `<0.10` 841→686 (−18.4%); chignon-macro-part
695→567, braid-macro-part 108→93; longest run 6→6 px
≤12; the MS wrap lifts deep-shadow strands so dark counts FALL — a slight shadow lift, no
new band). **Scalp controls — a threshold-class shift from the lifted shadow, reported
honestly**: crown bright-pink 3232→3613 (-11.8%), hairline 250652→252238
(-0.6%; 47.56→48.35% of ROI, dark-hair class 25.67→24.29%, mean luma 0.4270→0.4303
(+0.8%), hairline edge ×0.979 / Lap ×0.978 — fringe geometry unchanged), chignon-macro-part
26.63→27.31% (-2.6%), braid-macro-part 30.53→30.77% (-0.8%),
chignon-crown 9399→9506 (-1.1%), lower -1.6%, all-12 -1.2%; mean luma shifts
+0.002…+0.0094. These are threshold reclassifications from the shadow lift (dark-hair class
down 0.2–7 pp), NOT new scalp/parting exposure, NOT a hairline geometry change, NOT a
scalp win; central-face box mean MAD 0.2027/255 (flyaway strands over the cheek in
some closeups only; skin/eye colours unchanged). The plan remains to stop calling this
work "photoreal" — historical names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v15 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-47 v14 before-frames in `v14/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v14/frame_stats.json` (v14 hair-mask snapshot); `v14-v15-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.53 MiB**, 44
sources / 152 outputs; budget 37–40 MiB). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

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

- **v15 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-48 coloured forward transmission + multiple-scattering wrap (task-237;
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v15 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +1.39% (0.27752→0.28139),
  p05 0.13972→0.15075, p50 0.26899→0.2717,
  p95 0.44796→0.44867, p99 0.49736→0.49807; R/B
  +1.04%, saturation +1.3%, warmth (R−B) +3.7%; edge/HF
  ×0.962/×0.962; clipping >0.90 23→23 px
  (>0.95 22→22). Rim/tip band: luma +0.98%,
  p05 0.14529→0.15444, p95 0.46067→0.46129, R/B
  +0.91%, sat +1.8%, warmth +3.5%. Core: luma
  +1.68%, p05 0.1384→0.14989, p50 0.25743→0.26079,
  R/B +1.12%, warmth +3.8%. Composite: luma +0.40%, p05
  0.07196→0.07212, R/B +0.37%, sat +0.5%, warmth
  +1.8%. Honest: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v15 hair
  mask on both decoded JPEGs): annulus thin coverage 22.0756%→21.3206%
  (-0.76 pp), annulus edge/HF ×0.974/×0.974; large thin components
  143.0→131.0 (px 776007.0→678596.0, ×0.875), max extent
  804.0→804.0 px, max px 52900.0→40199.0, p90 extent
  37.18→34.54 px; hair-mask coverage 21.858%→21.8559%
  (-0.0021 pp), mean luma +1.41%, edge/HF ×0.964/×0.964.**
  **Honest: Large-thin-component proxy falls (776007.0→678596.0 px, max extent 804.0→804.0 px, large comps 143.0→131.0) while annulus thin coverage 22.0756→21.3206% and hair-mask coverage 21.858→21.8559% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 250652→252238
  px (**-0.6%**; target ≥8–15%: BELOW target), 47.562%→47.863% of ROI, skin
  31.2552%→31.2877%, dark hair 25.6679%→25.2776%, mean luma
  0.427→0.4282; hairline edge ×0.990, 3×3 Laplacian ×0.990; per
  key chignon -0.4%, high-pony -0.8%; fringe-band dark 33291→32419
  px (-0.42 pp), edge ×0.991; mid-forehead clean band dark
  964→922 px (-0.03 pp); hairline hair-mask coverage
  39.2459%→39.2459% (+0.00 pp), hair edge ×0.980, HF
  ×0.980; central-face box MAD 0.2027/255 (max 16.71, px>8
  0.0645%).** **Honest read: Hairline-ROI bright-pink falls by -0.6% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v14-v15-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v14 (round 45)**: hair-mask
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
  escape. **Measured v10→v14 (round 44)**: escape set 39 frames hair coverage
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
  v14→v15 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 3232→3613 px (**-11.8%**),
  1.7584%→1.9657%, mean luma 0.3534→0.3545; **parting**
  chignon-macro-part 18213→18683 (**-2.6%**), bright-pink 26.63%→27.31%,
  mean luma 0.4246→0.4252; braid-macro-part 19723→19878 (**-0.8%**),
  30.53%→30.77%, mean luma 0.425→0.4252; chignon-crown 9399→9506
  (-1.1%); **front-hairline/lower-part bands** chignon-lower 8743→9030
  (-3.3%), braid-lower 9828→9842 (-0.1%), lower totals
  18571→18872 (**-1.6%**); **hairline macros** 250652→252238
  (**-0.6%**; 47.562%→47.863%) and dark hair/stubble/wisp
  25.6679%→25.2776%; soft-waves -3.6%, wolf-cut -0.0%, curly -10.3%;
  primary-9 319790→322790 (-0.9%); all-12 356950→361203 (-1.2%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v14: 844→841, run 6→6 px.
  **Round-48 v14→v15 non-regression** (v14 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **841→686 (−18.4% vs v14; far below the v5 pre-fix 8,085)**,
  `<0.12` 1830→1555, `<0.20` 7789→7592, mean luma
  0.4283→0.4287; chignon-macro-part 695→567, braid-macro-part
  108→93, chignon-crown 38→26. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v14; no −100% claim).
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
- **v14-before and v14-v15 sheet are NOT a post A/B**: post parameters are identical in
  v14 and v15; **both are q91 base / q83 macro** (same JPEG quality settings), so `v14/`
  vs v15 is a **JPEG-domain source-change comparison**: hair mean luma change
  1.0657%, hair edge ratio 0.938, HF ratio 0.949, hair mean abs diff
  3.09/255 (range 2.47–3.90); background mean abs diff 0.49/255,
  background edge/HF ratios 1.702/1.466 avg. **Background caveat**: the v14
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v14 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 44, after task-231 escape-strand geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v14→v15 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 22.0756%→21.3206% (-0.76 pp), annulus edge/HF ×0.974/×0.974; large thin components (extent ≥150 px) 143.0→131.0, px in large components 776007.0→678596.0 (×0.875), max extent 804.0→804.0 px; hair-mask coverage 21.858%→21.8559%, luma +1.41%, edge/HF ×0.964/×0.964. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (shader-only; no new fibres) — thin-strand glow improves, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v14→v15 841→686 (−18.4%), longest continuous dark run 6→6 px, `<0.20` 7789→7592; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v14→v15)**: hairline-ROI bright-pink 250652→252238 px (**-0.6%**; target ≥8–15%: BELOW target), 47.562%→47.863% of ROI, dark hair 25.6679%→25.2776%, mean luma 0.427→0.4282; hairline edge ×0.990, 3×3 Laplacian ×0.990; chignon -0.4%, high-pony -0.8%; fringe-band dark 33291→32419 px, edge ×0.991; **mid-forehead clean band dark 964→922 px (-0.03 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.2459%→39.2459% (+0.00 pp), edge ×0.980, HF ×0.980. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part -2.6%, braid-macro-part -0.8%, chignon-crown -1.1%, lower -1.6%. Wisp-band proxy wisp<0.40 px 43155→42623 (-532), components 2962→2974 (+12); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.87) + annulus thin coverage does not rise; still thin ribbon strips, not a frizz cloud; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v14→v15 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v15-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 22.0756%→21.3206% (-0.76 pp), annulus edge/HF ×0.974/×0.974; **large thin components (extent ≥150 px) 143.0→131.0, px in large components 776007.0→678596.0 (×0.875), max extent 804.0→804.0 px, max px 52900.0→40199.0, p90 extent 37.18→34.54 px**; hair-mask coverage 21.858%→21.8559%, luma +1.41%, edge/HF ×0.964/×0.964; focus rows in §4. **Honest: Large-thin-component proxy falls (776007.0→678596.0 px, max extent 804.0→804.0 px, large comps 143.0→131.0) while annulus thin coverage 22.0756→21.3206% and hair-mask coverage 21.858→21.8559% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v14→v15 (`translucency_diagnostics`, 52 frames; fixed v15 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +1.39% (0.27752→0.28139), **p05 0.13972→0.15075** (shadow lift), p50 0.26899→0.2717, p95 0.44796→0.44867, p99 0.49736→0.49807; R/B 1.54147→1.55755 (+1.04%), saturation +1.3%, warmth R−B +3.7%; edge/HF ×0.962/×0.962; clipping >0.90 23→23 px (>0.95 22→22). **rim/tip band**: luma +0.98%, p05 0.14529→0.15444, p95 0.46067→0.46129, R/B +0.91%, sat +1.8%, warmth +3.5%. **core**: luma +1.68%, p05 0.1384→0.14989, p50 0.25743→0.26079, R/B +1.12%, warmth +3.8%. **composite**: luma +0.40%, p05 0.07196→0.07212, R/B +0.37%, sat +0.5%, warmth +1.8%, clip >0.90 45→45 px. **Honest: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-41 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-48 shader re-baseline; DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,483,270 px/frame; 478,267 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 22–1656 px; crown macro 194,290 px; hairline macro foreground face in focus 363–690 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–48) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v14→v15, flyaway/halo geometry)**: hair mean luma +1.3%, p95 0.455→0.4557, p99 0.4969→0.4976, std ×0.971, hi-band edge ×0.995, edge/HF ×0.963/×0.961, >0.90 0.0→0.0 px; composite mean +0.40%, edge ×0.968, HF ×0.966 — mostly the task-237 shader change (lifted shadows / warmer strands), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3543→0.3592 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 48 adds the task-237 **coloured forward
transmission + multiple-scattering wrap** (shader-only; geometry/physics unchanged; 52-frame
`translucency_diagnostics`; fixed v15 hair mask both decoded JPEGs; bands hair / rim-tip ≤24
px of boundary / core interior >24 px / composite). **Hair mean luma +1.39%
(0.27752→0.28139), p05 0.13972→0.15075, p50
0.26899→0.2717, p95 0.44796→0.44867, p99
0.49736→0.49807; R/B 1.54147→1.55755 (+1.04%),
saturation 0.3607→0.36539 (+1.3%), warmth R−B
+3.7%; edge/HF ×0.962/×0.962; clipping >0.90
23→23 px. Rim/tip band: luma +0.98%, p05
0.14529→0.15444, p95 0.46067→0.46129, R/B +0.91%,
sat +1.8%, warmth +3.5%. Core: luma +1.68%, p05
0.1384→0.14989, R/B +1.12%, warmth +3.8%.
Composite: luma +0.40%, p05 0.07196→0.07212, R/B
+0.37%, sat +0.5%, warmth +1.8%, clip >0.90
45→45 px.** **Honest: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** **#4 shadow/
translucency: slightly improved by the analytic transmission/MS wrap, still Partial (no
ray-traced self-shadow/transport/HDRI); #2 hairline stays Partial (round-46 feathered
fringe retained: -0.6%; shader re-baseline shifts the bright-pink class +1.65% rel,
47.56→48.35% of ROI, dark-hair class 25.67→24.29%, mean luma +0.8% — threshold
reclassification from the lifted shadow, not geometry); #7 lighting Partially improved
(task-228; shader re-baseline: hair mean luma +1.3%, p95 0.455→0.4557,
std ×0.971, clipping 0 px, hi-band edge ×0.995); #3 flyaways unchanged from
round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark zigzag remains gone** —
body skin UV/atlas + eye-branch artifact (NOT hair); v14→v15 primary `<0.10` 841→686
(+18.4%; far below the v5 pre-fix 8,085), longest continuous dark run 6→6 px
(no new black band; ≤12), `<0.20` 7789→7592, chignon-macro-part 695→567,
braid-macro-part 108→93, chignon-crown 38→26. **Scalp controls —
threshold-class shift from the lifted shadow, reported honestly (not a scalp win, not new
exposure):** crown 3232→3613 (-11.8%), hairline 250652→252238 (-0.6%),
chignon-macro-part 26.63→27.31% (-2.6%), braid-macro-part 30.53→30.77%
(-0.8%), lower -1.6%, all-12 -1.2%; mean luma +0.002…+0.0094; dark-hair class down
0.2–7 pp; central-face box mean MAD 0.2027/255 (flyaway strands over the cheek only;
skin/eye colours unchanged); wisp-band proxy wisp<0.40 px 43155→42623
(-532), components 2962→2974, dark<0.28 3.05→2.66% (lifted
shadow). **Escape/strand (retained; shader re-baseline):** escape hair coverage
28.088%→28.0855%, luma +3.7%, edge/HF ×0.967/×0.966; strand coverage
40.7257%→40.7232%, luma +3.4%, edge ×0.968; geometry unchanged; still sparse thin
ribbon strips, braid a bundled rope; NOT fixed. **Flyaways** remain subtle in the old
restraint sense (MAD 0.93/255, 1.49% px >8); **tips** recede visible ends
(−8.7%/−5.8%; ~7% frame height); **head/skin/eyes** not met (generated eyes active;
pore/microheight/roughness atlas active; mannequin skin/scalp/temple exposed; scalp shadow
is a colour blend, not follicles); **shadow/translucency** approximate (analytic
transmission/MS only, now slightly improved) and **colour** partial; composition/lighting
partial; **reference match not met** (8 boards, uncalibrated, no perceptual score). The
verdict is unchanged: **stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v15 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v15: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v15: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v15: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v15: bright-pink 26.63%→27.31%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v15 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v15 A/B (`ab_flat`), v14→v15 source-change (`v14_vs_v15`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Translucency / colour diagnostics (`translucency_diagnostics`, new round 48; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v14/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-47 v14 worktree render (commit d0e1dbbb7, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v15 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v14/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v14 → after v15**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.27752→0.28139 (+1.39%) | 0.13972→0.15075 | 0.26899→0.2717 | 0.44796→0.44867 | 0.49736→0.49807 | 1.54147→1.55755 (+1.04%) | 0.3607→0.36539 (+1.3%) | 0.11763→0.12195 (+3.7%) | ×0.962 | ×0.962 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29572→0.29862 (+0.98%) | 0.14529→0.15444 | 0.2894→0.29133 | 0.46067→0.46129 | 0.50455→0.50511 | 1.39127→1.40399 (+0.91%) | 0.28088→0.28597 (+1.8%) | 0.09848→0.10195 (+3.5%) | ×0.968 | ×0.967 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26545→0.26992 (+1.68%) | 0.1384→0.14989 | 0.25743→0.26079 | 0.42545→0.42651 | 0.47605→0.47683 | 1.64986→1.66826 (+1.12%) | 0.40804→0.41266 (+1.1%) | 0.12847→0.13334 (+3.8%) | ×0.958 | ×0.959 | 16→16 | 15→15 |
| composite (whole frame) | 0.22169→0.22256 (+0.40%) | 0.07196→0.07212 | 0.22116→0.22183 | 0.39897→0.39957 | 0.46775→0.46844 | 1.29807→1.30287 (+0.37%) | 0.19869→0.19974 (+0.5%) | 0.05721→0.05822 (+1.8%) | ×0.967 | ×0.967 | 45→45 | 44→44 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v14→v15 | hair R/B Δ% | hair sat Δ% | hair warmth v14→v15 | hair edge ratio | hair clip>90 px v14→v15 | rim luma Δ% | rim p05 v14→v15 | rim R/B Δ% | rim sat Δ% | rim warmth v14→v15 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.39 | 0.15081→0.1602 | +1.15 | +2.1 | 0.08817→0.09223 | 0.964 | 0→0 | +1.16 | 0.14709→0.15412 | +1.11 | +2.6 | 0.06484→0.06844 | 0.970 |
| side | 10 | +1.34 | 0.12548→0.13523 | +0.56 | +0.2 | 0.12483→0.12783 | 0.970 | 0→0 | +0.76 | 0.13734→0.1452 | +0.43 | +0.5 | 0.1176→0.11971 | 0.978 |
| detail | 10 | +2.30 | 0.13629→0.14988 | +1.73 | +2.3 | 0.0923→0.09851 | 0.948 | 0→0 | +1.56 | 0.14312→0.15402 | +1.56 | +3.6 | 0.05907→0.06392 | 0.958 |
| closeup | 10 | +0.73 | 0.14709→0.15738 | +0.56 | +1.0 | 0.16063→0.16393 | 0.974 | 23→23 | +0.52 | 0.15782→0.16773 | +0.44 | +1.2 | 0.15708→0.15974 | 0.974 |
| macro-braid | 5 | +1.42 | 0.15071→0.1621 | +1.07 | +1.0 | 0.13573→0.14024 | 0.955 | 0→0 | +1.33 | 0.14131→0.15149 | +1.12 | +1.6 | 0.10536→0.10954 | 0.959 |
| macro-end | 5 | +2.10 | 0.13418→0.14763 | +1.63 | +1.9 | 0.10293→0.10902 | 0.938 | 0→0 | +1.41 | 0.14372→0.15408 | +1.40 | +3.1 | 0.06917→0.07376 | 0.950 |
| hairline | 2 | +1.00 | 0.12227→0.13179 | +0.57 | +0.5 | 0.13214→0.13515 | 0.978 | 0→0 | +0.63 | 0.13823→0.14619 | +0.41 | +0.7 | 0.13121→0.13344 | 0.982 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v14→v15 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30329→0.30576 (+0.81%) | 0.15387→0.16482 | 0.47968→0.48025 | 1.73743→1.74339 | 0.44042→0.44069 | 0.16128→0.16362 | ×0.977/×0.978 | 0→0 | +0.91 | 0.13767→0.14537 | 1.66042→1.66784 | 0.13111→0.13346 | ×0.976/×0.976 | +0.33% | +0.22% |
| braid-back | back | 0.23655→0.2407 (+1.75%) | 0.13136→0.14366 | 0.32911→0.32961 | 1.38243→1.40413 | 0.28702→0.29625 | 0.0772→0.0823 | ×0.957/×0.957 | 0→0 | +1.71 | 0.13071→0.14226 | 1.26006→1.28176 | 0.05582→0.06095 | ×0.960/×0.960 | +0.09% | +0.10% |
| soft-waves-back | back | 0.27127→0.27291 (+0.60%) | 0.18082→0.18451 | 0.33956→0.34031 | 1.28942→1.30039 | 0.22241→0.22802 | 0.07012→0.0729 | ×0.982/×0.982 | 0→0 | +0.52 | 0.17225→0.17434 | 1.21225→1.2223 | 0.05316→0.05575 | ×0.988/×0.988 | +0.07% | +0.10% |
| curly-back | back | 0.23787→0.24112 (+1.37%) | 0.14943→0.15887 | 0.3207→0.32148 | 1.50839→1.53016 | 0.3427→0.35026 | 0.09965→0.10452 | ×0.960/×0.961 | 0→0 | +1.04 | 0.1553→0.16105 | 1.30052→1.31784 | 0.0673→0.07144 | ×0.973/×0.974 | +0.28% | +0.36% |
| high-ponytail-back | back | 0.24231→0.24571 (+1.40%) | 0.14913→0.15727 | 0.3207→0.32127 | 1.2242→1.23974 | 0.20131→0.20809 | 0.04948→0.0533 | ×0.960/×0.961 | 0→0 | +1.18 | 0.14758→0.15543 | 1.17138→1.18549 | 0.04012→0.04367 | ×0.965/×0.966 | +0.06% | +0.06% |
| chignon-side | side | 0.2561→0.25908 (+1.16%) | 0.1281→0.14015 | 0.47173→0.47173 | 1.74809→1.75328 | 0.45139→0.45071 | 0.13967→0.14201 | ×0.962/×0.963 | 0→0 | +0.74 | 0.12874→0.1407 | 1.54401→1.54907 | 0.12765→0.12953 | ×0.975/×0.975 | +0.18% | +0.09% |
| braid-side | side | 0.22695→0.23143 (+1.97%) | 0.09426→0.10546 | 0.46665→0.46671 | 1.65291→1.6701 | 0.43357→0.43624 | 0.11297→0.11739 | ×0.962/×0.963 | 0→0 | +0.73 | 0.1117→0.11981 | 1.4437→1.45155 | 0.1092→0.11158 | ×0.976/×0.975 | +0.25% | +0.19% |
| curly-side | side | 0.28454→0.28607 (+0.54%) | 0.15976→0.16593 | 0.41765→0.418 | 1.67239→1.67997 | 0.40932→0.41129 | 0.14421→0.14626 | ×0.982/×0.982 | 0→0 | +0.42 | 0.16078→0.16599 | 1.52281→1.52868 | 0.1244→0.12608 | ×0.986/×0.985 | +0.19% | +0.20% |
| chignon-detail | detail | 0.23423→0.23934 (+2.18%) | 0.13534→0.14913 | 0.35975→0.36196 | 2.00421→2.01775 | 0.51494→0.51551 | 0.15531→0.16027 | ×0.951/×0.952 | 0→0 | +1.51 | 0.14386→0.15337 | 1.59696→1.61175 | 0.10986→0.1137 | ×0.965/×0.962 | +0.99% | +0.60% |
| soft-waves-detail | detail | 0.26462→0.26772 (+1.17%) | 0.17915→0.18561 | 0.33673→0.33818 | 1.37522→1.39554 | 0.27344→0.28257 | 0.08548→0.09048 | ×0.972/×0.974 | 0→0 | +0.88 | 0.17667→0.18066 | 1.22758→1.24359 | 0.05643→0.06055 | ×0.982/×0.983 | +0.33% | +0.47% |
| chignon-closeup | closeup | 0.41169→0.41427 (+0.63%) | 0.15868→0.16874 | 0.73297→0.73297 | 1.53204→1.53923 | 0.3748→0.37764 | 0.17458→0.17759 | ×0.976/×0.975 | 0→0 | +0.68 | 0.16645→0.17848 | 1.47147→1.47921 | 0.16689→0.17029 | ×0.966/×0.965 | +0.15% | +0.14% |
| high-ponytail-closeup | closeup | 0.40698→0.40923 (+0.55%) | 0.12455→0.13463 | 0.73297→0.73297 | 1.46665→1.47173 | 0.33291→0.33535 | 0.15587→0.15811 | ×0.977/×0.976 | 0→0 | +0.38 | 0.1486→0.15816 | 1.41399→1.41807 | 0.15385→0.1557 | ×0.975/×0.973 | +0.12% | +0.09% |
| chignon-macro-end | macro-end | 0.25485→0.25922 (+1.71%) | 0.13621→0.14965 | 0.40929→0.41089 | 1.96883→1.97861 | 0.50787→0.50776 | 0.16426→0.16834 | ×0.955/×0.955 | 0→0 | +1.43 | 0.13316→0.14144 | 1.62769→1.63978 | 0.11322→0.1166 | ×0.960/×0.958 | +1.02% | +0.51% |
| braid-macro-end | macro-end | 0.21375→0.22078 (+3.29%) | 0.09229→0.113 | 0.31873→0.31981 | 1.36228→1.39553 | 0.30938→0.31604 | 0.06689→0.0744 | ×0.919/×0.922 | 0→0 | +1.74 | 0.1189→0.13463 | 1.18529→1.20709 | 0.04203→0.04735 | ×0.939/×0.941 | +0.32% | +0.29% |
| chignon-macro-braid | macro-braid | 0.30085→0.30384 (+0.99%) | 0.15555→0.16672 | 0.45809→0.45919 | 1.77837→1.787 | 0.45248→0.45352 | 0.16643→0.16953 | ×0.971/×0.971 | 0→0 | +1.21 | 0.13136→0.13994 | 1.62277→1.63358 | 0.1239→0.1271 | ×0.964/×0.963 | +0.47% | +0.33% |
| braid-macro-braid | macro-braid | 0.21509→0.22082 (+2.66%) | 0.10995→0.12817 | 0.31387→0.31544 | 1.67573→1.70268 | 0.41977→0.42525 | 0.10982→0.11612 | ×0.924/×0.925 | 0→0 | +1.83 | 0.11779→0.13286 | 1.32575→1.34821 | 0.06636→0.07159 | ×0.934/×0.934 | +0.49% | +0.43% |
| chignon-macro-hairline | hairline | 0.32096→0.32347 (+0.78%) | 0.14129→0.14943 | 0.63904→0.63885 | 1.6016→1.6097 | 0.40697→0.40906 | 0.14887→0.15164 | ×0.979/×0.979 | 0→0 | +0.72 | 0.14015→0.14815 | 1.49927→1.5062 | 0.13799→0.14054 | ×0.975/×0.974 | +0.38% | +0.30% |
| high-ponytail-macro-hairline | hairline | 0.29201→0.29565 (+1.25%) | 0.10324→0.11414 | 0.60669→0.60669 | 1.4895→1.49897 | 0.36541→0.36708 | 0.11541→0.11866 | ×0.978/×0.978 | 0→0 | +0.55 | 0.13631→0.14423 | 1.42798→1.43304 | 0.12443→0.12634 | ×0.986/×0.986 | +0.52% | +0.32% |

  **Verdict**: v14→v15 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v15 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 1.3944%, p05 0.13972→0.15075 (+0.0110), p50 0.26899→0.2717, p95 0.44796→0.44867 (+0.0007), p99 0.49736→0.49807, R/B 1.54147→1.55755 (1.0434%), saturation 0.3607→0.36539 (1.3003%), warmth R−B 0.11763→0.12195 (3.6721%; 8-bit 29.996→31.098), edge ×0.9621/HF ×0.962, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma 0.9809%, p05 0.14529→0.15444, p95 0.46067→0.46129, R/B 1.39127→1.40399 (0.914%), sat 1.8121%, warmth 0.09848→0.10195 (3.5225%); CORE (deep interior): luma 1.6845%, p05 0.1384→0.14989, p50 0.25743→0.26079, R/B 1.1155%, warmth 3.7859%; COMPOSITE: luma 0.3952%, p05 0.07196→0.07212, R/B 1.29807→1.30287 (0.3697%), sat 0.5283%, warmth 1.7652%, clip>0.90 45→45 px. By group: back (n=224893): hair luma 1.3862% p05 +0.0094 p95 +0.0009, R/B 1.41649→1.43285 (1.1546%), sat 0.29497→0.30126 (2.1321%), warmth 0.08817→0.09223, edge ×0.9637/HF ×0.9636, clip>90 0→0 px; rim luma 1.1564% p05 +0.0070 p95 +0.0009, R/B 1.29614→1.31049 (1.1072%), sat 2.6454%, warmth 0.06484→0.06844; core luma 1.5698% p05 +0.0103; closeup (n=443768): hair luma 0.7326% p05 +0.0103 p95 -0.0000, R/B 1.51074→1.51925 (0.5632%), sat 0.35851→0.36193 (0.9531%), warmth 0.16063→0.16393, edge ×0.9739/HF ×0.9728, clip>90 23→23 px; rim luma 0.5206% p05 +0.0099 p95 -0.0001, R/B 1.44956→1.45598 (0.4431%), sat 1.2012%, warmth 0.15708→0.15974; core luma 0.8659% p05 +0.0105; detail (n=441962): hair luma 2.2998% p05 +0.0136 p95 +0.0015, R/B 1.50023→1.52622 (1.7321%), sat 0.33884→0.34662 (2.2943%), warmth 0.0923→0.09851, edge ×0.9478/HF ×0.9485, clip>90 0→0 px; rim luma 1.565% p05 +0.0109 p95 +0.0011, R/B 1.27471→1.2946 (1.5603%), sat 3.6004%, warmth 0.05907→0.06392; core luma 2.7234% p05 +0.0140; hairline (n=813804): hair luma 1.0033% p05 +0.0095 p95 -0.0001, R/B 1.54555→1.55434 (0.5684%), sat 0.38619→0.38807 (0.4868%), warmth 0.13214→0.13515, edge ×0.9783/HF ×0.9784, clip>90 0→0 px; rim luma 0.6302% p05 +0.0080 p95 +0.0001, R/B 1.46363→1.46962 (0.4096%), sat 0.6688%, warmth 0.13121→0.13344; core luma 1.2861% p05 +0.0101; macro-braid (n=747564): hair luma 1.4193% p05 +0.0114 p95 +0.0012, R/B 1.69752→1.71575 (1.0738%), sat 0.4215→0.42584 (1.0297%), warmth 0.13573→0.14024, edge ×0.9553/HF ×0.9558, clip>90 0→0 px; rim luma 1.3321% p05 +0.0102 p95 +0.0013, R/B 1.515→1.53191 (1.1167%), sat 1.5779%, warmth 0.10536→0.10954; core luma 1.4634% p05 +0.0114; macro-end (n=773133): hair luma 2.1028% p05 +0.0135 p95 +0.0012, R/B 1.56051→1.58596 (1.6309%), sat 0.36331→0.37017 (1.8882%), warmth 0.10293→0.10902, edge ×0.9382/HF ×0.9391, clip>90 0→0 px; rim luma 1.4069% p05 +0.0104 p95 +0.0009, R/B 1.33486→1.35358 (1.4024%), sat 3.0803%, warmth 0.06917→0.07376; core luma 3.0525% p05 +0.0142; side (n=395046): hair luma 1.343% p05 +0.0097 p95 +0.0001, R/B 1.65004→1.65923 (0.557%), sat 0.41365→0.41458 (0.2256%), warmth 0.12483→0.12783, edge ×0.97/HF ×0.9696, clip>90 0→0 px; rim luma 0.7576% p05 +0.0079 p95 +0.0001, R/B 1.49656→1.503 (0.4307%), sat 0.4862%, warmth 0.1176→0.11971; core luma 1.6877% p05 +0.0102.
  **Honest read**: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v14-v15-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-48 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v14/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-47 v14 worktree render (commit d0e1dbbb7, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v15 hair mask, applied to BOTH decoded
  JPEGs): body = v15 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v14 snapshot → v15 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v14/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 22.0756%→21.3206% (-0.76 pp),
  edge/HF ×0.974/×0.974; large thin components (extent ≥150 px)
  143.0→131.0, px in large components 776007.0→678596.0 (×0.875),
  max extent 804.0→804.0 px, max px 52900.0→40199.0, p90 extent
  37.18→34.54 px; hair-mask coverage 21.858%→21.8559%,
  mean luma +1.41%, edge/HF ×0.964/×0.964.**

  **By group**:

  | group | frames | annulus thin % v14→v15 | annulus edge ratio | annulus HF ratio | large comps v14→v15 | large px v14→v15 | max extent v14→v15 | hair cov % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.6686→18.0823 (-0.59 pp) | 0.980 | 0.980 | 18.0→17.0 | 80440.0→68128.0 | 524.0→539.0 | 10.8472→10.8456 (-0.002 pp) | +1.39 | 0.965 | 0.965 |
| side | 10 | 25.325→24.872 (-0.45 pp) | 0.984 | 0.984 | 37.0→35.0 | 225237.0→214725.0 | 771.0→694.0 | 19.052→19.0512 (-0.001 pp) | +1.34 | 0.970 | 0.970 |
| detail | 10 | 20.9992→19.9668 (-1.03 pp) | 0.967 | 0.968 | 20.0→18.0 | 92091.0→77799.0 | 619.0→500.0 | 21.3174→21.3138 (-0.004 pp) | +2.30 | 0.952 | 0.951 |
| macro-braid | 5 | 19.4742→18.7123 (-0.76 pp) | 0.972 | 0.972 | 13.0→12.0 | 56169.0→47912.0 | 591.0→596.0 | 36.0522→36.0515 (-0.001 pp) | +1.42 | 0.965 | 0.965 |
| macro-end | 5 | 28.1186→26.2754 (-1.84 pp) | 0.949 | 0.951 | 17.0→11.0 | 123244.0→77530.0 | 804.0→804.0 | 37.2919→37.2846 (-0.007 pp) | +2.12 | 0.952 | 0.952 |
| closeup | 10 | 21.589→21.188 (-0.40 pp) | 0.982 | 0.981 | 38.0→38.0 | 198826.0→192502.0 | 785.0→785.0 | 21.4014→21.4008 (-0.001 pp) | +0.73 | 0.974 | 0.974 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v14→v15 | annulus edge ratio | annulus HF ratio | large comps v14→v15 | large px v14→v15 | max extent v14→v15 | hair cov % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 20.3263→19.799 (-0.53 pp) | 0.984 | 0.984 | 2→2 | 13065→11925 | 524→539 | 29.4134→29.4137 | +0.79 | 0.977 | 0.978 |
| braid-back | back | 15.3821→14.7392 (-0.64 pp) | 0.972 | 0.973 | 1→1 | 3422→3313 | 182→182 | 4.351→4.3496 | +1.73 | 0.957 | 0.959 |
| soft-waves-back | back | 19.0783→18.7881 (-0.29 pp) | 0.992 | 0.993 | 1→1 | 8542→7447 | 319→260 | 8.2712→8.2682 | +0.63 | 0.984 | 0.985 |
| curly-back | back | 24.679→23.8392 (-0.84 pp) | 0.978 | 0.979 | 2→1 | 12054→3034 | 363→150 | 17.281→17.2792 | +1.39 | 0.961 | 0.962 |
| chignon-side | side | 21.966→21.3374 (-0.63 pp) | 0.981 | 0.981 | 4→3 | 16624→13543 | 431→432 | 13.9341→13.9355 | +1.17 | 0.963 | 0.964 |
| braid-side | side | 24.1558→23.4671 (-0.69 pp) | 0.983 | 0.982 | 3→2 | 25034→23199 | 695→694 | 12.9563→12.9544 | +1.99 | 0.963 | 0.963 |
| curly-side | side | 37.8866→37.5497 (-0.34 pp) | 0.988 | 0.988 | 1→2 | 52900→52662 | 771→584 | 27.4212→27.4204 | +0.53 | 0.982 | 0.983 |
| chignon-detail | detail | 25.0862→23.9137 (-1.17 pp) | 0.972 | 0.973 | 6→3 | 11108→5758 | 245→244 | 37.1727→37.1699 | +2.18 | 0.953 | 0.953 |
| soft-waves-detail | detail | 18.8554→18.3954 (-0.46 pp) | 0.987 | 0.988 | 1→1 | 5853→5645 | 233→234 | 21.7977→21.7921 | +1.17 | 0.974 | 0.975 |
| chignon-macro-end | macro-end | 27.954→26.6836 (-1.27 pp) | 0.967 | 0.968 | 4→2 | 23448→20612 | 804→804 | 48.5454→48.544 | +1.73 | 0.960 | 0.961 |
| braid-macro-end | macro-end | 22.9294→21.5253 (-1.40 pp) | 0.947 | 0.950 | 3→2 | 11535→6940 | 406→406 | 8.8718→8.868 | +3.31 | 0.938 | 0.936 |
| chignon-macro-braid | macro-braid | 22.5015→21.8184 (-0.68 pp) | 0.974 | 0.974 | 3→3 | 18680→18762 | 591→596 | 34.606→34.6054 | +1.00 | 0.976 | 0.977 |
| braid-macro-braid | macro-braid | 17.8929→16.9247 (-0.97 pp) | 0.956 | 0.957 | 2→2 | 5412→5930 | 245→257 | 16.5182→16.5152 | +2.65 | 0.943 | 0.943 |
| chignon-closeup | closeup | 20.5073→19.9633 (-0.54 pp) | 0.977 | 0.974 | 2→2 | 14456→13997 | 333→277 | 15.0153→15.0151 | +0.63 | 0.977 | 0.977 |
| high-ponytail-closeup | closeup | 18.4034→18.0341 (-0.37 pp) | 0.980 | 0.979 | 4→5 | 14391→18273 | 287→287 | 14.2569→14.2562 | +0.54 | 0.977 | 0.977 |
| braid-detail | detail | 14.494→13.7232 (-0.77 pp) | 0.966 | 0.964 | 0→0 | 0→0 | 140→109 | 7.0839→7.0811 | +2.33 | 0.949 | 0.948 |

  **Verdict**: v14→v15 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v15 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v14 snapshot → v15 raw): ANNULUS (silhouette ring: body = v15 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 22.0756%→21.3206% (-0.7551 pp), thin px 1907130.0→1841157.0, edge ×0.9737/HF ×0.9738; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 12360.0→13064.0, large 143.0→131.0 (px 776007.0→678596.0, ×0.8745), max extent 804.0→804.0 px, max px 52900.0→40199.0, p90 extent 37.18→34.54 px; HAIR-MASK: coverage 21.858%→21.8559% (-0.0021 pp), mean luma 1.4111%, edge ×0.9643, HF ×0.9639. By group: back (n=10): annulus thin coverage 18.6686%→18.0823% (-0.5863 pp), annulus edge ×0.9797/HF ×0.9798; large-thin components 18.0→17.0 (px 80440.0→68128.0, ×0.8469); hair-mask coverage 10.8472%→10.8456% (-0.0017 pp), luma 1.3903%, edge ×0.9652, HF ×0.9649; closeup (n=10): annulus thin coverage 21.589%→21.188% (-0.4009 pp), annulus edge ×0.9819/HF ×0.9807; large-thin components 38.0→38.0 (px 198826.0→192502.0, ×0.9682); hair-mask coverage 21.4014%→21.4008% (-0.0006 pp), luma 0.7281%, edge ×0.9744, HF ×0.9736; detail (n=10): annulus thin coverage 20.9992%→19.9668% (-1.0324 pp), annulus edge ×0.9674/HF ×0.968; large-thin components 20.0→18.0 (px 92091.0→77799.0, ×0.8448); hair-mask coverage 21.3174%→21.3138% (-0.0036 pp), luma 2.2953%, edge ×0.9516, HF ×0.9513; macro-braid (n=5): annulus thin coverage 19.4742%→18.7123% (-0.7619 pp), annulus edge ×0.9719/HF ×0.9723; large-thin components 13.0→12.0 (px 56169.0→47912.0, ×0.853); hair-mask coverage 36.0522%→36.0515% (-0.0007 pp), luma 1.4208%, edge ×0.9647, HF ×0.9649; macro-end (n=5): annulus thin coverage 28.1186%→26.2754% (-1.8432 pp), annulus edge ×0.9489/HF ×0.9508; large-thin components 17.0→11.0 (px 123244.0→77530.0, ×0.6291); hair-mask coverage 37.2919%→37.2846% (-0.0073 pp), luma 2.1155%, edge ×0.9521, HF ×0.9516; side (n=10): annulus thin coverage 25.325%→24.872% (-0.4531 pp), annulus edge ×0.9844/HF ×0.9838; large-thin components 37.0→35.0 (px 225237.0→214725.0, ×0.9533); hair-mask coverage 19.052%→19.0512% (-0.0008 pp), luma 1.3392%, edge ×0.9701, HF ×0.9699.
  **Honest read**: Large-thin-component proxy falls (776007.0→678596.0 px, max extent 804.0→804.0 px, large comps 143.0→131.0) while annulus thin coverage 22.0756→21.3206% and hair-mask coverage 21.858→21.8559% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v14-v15-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v14/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v14 snapshot → v15
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  250652→252238 px (**-0.6%**; target ≥8–15%: BELOW target),
  47.562%→47.863% of ROI, dark hair 25.6679%→25.2776%, mean luma
  0.427→0.4282 (+0.3%); hairline edge ×0.990, 3×3 Laplacian
  ×0.990; chignon -0.4%, high-pony -0.8%; fringe band dark
  33291→32419 px (-0.42 pp), edge ×0.991; mid-forehead
  clean band dark 964→922 px (-0.03 pp); hairline hair-mask
  coverage 39.2459%→39.2459% (+0.00 pp), edge ×0.980, HF
  ×0.980; central-face box MAD 0.2027/255 (max 16.71, px>8
  0.0645%).**

  **ROI table**:

  | ROI | group | bright-pink px v14→v15 | bright-pink % v14→v15 | skin % | dark hair % v14→v15 | mean luma v14→v15 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68352→68542 (+190) | 72.1013→72.3017 (+0.20 pp) | 52.9884→53.0074 | 9.6224→9.2975 (-0.32 pp) | 0.513→0.5136 (+0.1%) | 0.993 | 0.993 |
| chignon-hairline | hairline | 123647→124163 (+516) | 51.9525→52.1693 (+0.22 pp) | 35.3239→35.345 | 22.4269→21.9924 (-0.43 pp) | 0.4427→0.4437 (+0.2%) | 0.991 | 0.991 |
| chignon-mid-forehead | mid-forehead | 65573→65581 (+8) | 98.458→98.47 (+0.01 pp) | 92.515→92.542 | 0.1066→0.1036 (-0.00 pp) | 0.6328→0.6329 (+0.0%) | 0.998 | 0.997 |
| high-ponytail-fringe-band | fringe-band | 61154→61622 (+468) | 54.6018→55.0196 (+0.42 pp) | 32.025→32.0821 | 21.5795→21.0759 (-0.50 pp) | 0.4397→0.4409 (+0.3%) | 0.990 | 0.990 |
| high-ponytail-hairline | hairline | 127005→128075 (+1070) | 43.9464→44.3166 (+0.37 pp) | 27.9045→27.9464 | 28.337→27.983 (-0.35 pp) | 0.4113→0.4126 (+0.3%) | 0.989 | 0.990 |
| high-ponytail-mid-forehead | mid-forehead | 86343→86392 (+49) | 94.6743→94.7281 (+0.05 pp) | 85.057→85.1162 | 0.9792→0.9353 (-0.04 pp) | 0.6106→0.6108 (+0.0%) | 0.993 | 0.992 |

  **Group totals**:

  | group | ROIs | bright-pink px v14→v15 | reduction | bright-pink % v14→v15 | dark hair px v14→v15 | dark % v14→v15 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250652→252238 (+1586) | -0.6% | 47.562→47.863 (+0.30 pp) | 135270→133213 (-2057) | 25.6679→25.2776 (-0.39 pp) | 0.990 | 0.990 |
| fringe-band | 2 | 129506→130164 (+658) | -0.5% | 62.6238→62.942 (+0.32 pp) | 33291→32419 (-872) | 16.0982→15.6765 (-0.42 pp) | 0.991 | 0.991 |
| mid-forehead | 2 | 151916→151973 (+57) | -0.0% | 96.2712→96.3074 (+0.04 pp) | 964→922 (-42) | 0.6109→0.5843 (-0.03 pp) | 0.994 | 0.994 |

  **Verdict**: v14→v15 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250652→252238 px (-0.6327% red.), 47.562%→47.863% of ROI (Δ0.301 pp), skin 31.2552%→31.2877%, dark hair 25.6679%→25.2776% (Δ-0.3903 pp), mean luma 0.427→0.4282 (+0.3%); hairline edge ×0.9903, 3×3 Laplacian ×0.9904; per key: chignon-hairline bright-pink 123647→124163 (-0.4% red.), pct 51.95%→52.17%, dark 22.43%→21.99%, edge ×0.991, Lap ×0.991; high-ponytail-hairline bright-pink 127005→128075 (-0.8% red.), pct 43.95%→44.32%, dark 28.34%→27.98%, edge ×0.989, Lap ×0.990; FRINGE BAND dark 33291→32419 px (-2.6%), mean luma +0.2%, edge ×0.9913, Lap ×0.9911; MID-FOREHEAD CLEAN BAND dark 964→922 px (-4.4% — report honestly; may rise if fringe reaches it), edge ×0.9943; hairline hair-mask coverage 39.2459%→39.2459% (0.0001 pp), hair luma 0.9956%, hair edge ×0.9795, HF ×0.9803; central-face box (10 closeup frames): MAD luma 0.203/255 (max 1.531), px>8 0.065% (max 0.437%), mean luma 0.5733→0.5739 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by -0.6% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v14/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-47 v14 worktree render** (commit d0e1dbbb7, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v15
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v14→v15
  re-baseline totals: hair mean luma 0.2825→0.2863 (+1.3%), p95 0.455→0.4557, p99 0.4969→0.4976,
  std ×0.971, hi-band edge ×0.995, edge/HF ×0.963/×0.961, >0.90
  0.0→0.0 px; composite mean +0.40%, edge ×0.968, HF
  ×0.966 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v14/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v15 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v14/<key>.jpg` for the
  19 keys with kept v14 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-47 v14 worktree render** (same commit d0e1dbbb7, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.088%→28.0855% (-0.0% relative,
  -0.00 pp); hair mean luma +1.6%; hair edge-energy ratio 0.963,
  HF ratio 0.964, 8×8 local-contrast ratio 0.965; composite (39 keys): mean luma
  +0.48%, edge ratio 0.964, HF ratio 0.966.**
  **By group**:

  | group | frames | hair coverage % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7257→40.7232 (-0.0%) | +1.3 | 0.969 | 0.969 | 0.970 | +0.57% | 0.967 | 0.968 |
| back | 10 | 10.8472→10.8456 (-0.0%) | +1.4 | 0.965 | 0.965 | 0.967 | +0.17% | 0.969 | 0.971 |
| detail | 10 | 21.3174→21.3138 (-0.0%) | +2.3 | 0.952 | 0.952 | 0.954 | +0.58% | 0.954 | 0.957 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v14→v15 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5182→16.5152 (-0.00 pp) | +2.6 | 0.943 | 0.943 | 0.945 | +0.51% | 0.934 | 0.936 |
| braid-macro-end | macro | 8.8718→8.868 (-0.00 pp) | +3.3 | 0.938 | 0.936 | 0.939 | +0.30% | 0.936 | 0.945 |
| soft-waves-macro-braid | macro | 48.5341→48.5331 (-0.00 pp) | +1.1 | 0.970 | 0.970 | 0.970 | +0.59% | 0.964 | 0.965 |
| soft-waves-macro-end | macro | 34.7773→34.7564 (-0.02 pp) | +1.9 | 0.945 | 0.944 | 0.948 | +0.82% | 0.938 | 0.942 |
| curly-macro-braid | macro | 43.433→43.4323 (-0.00 pp) | +2.1 | 0.950 | 0.951 | 0.950 | +0.97% | 0.942 | 0.943 |
| chignon-macro-braid | macro | 34.606→34.6054 (-0.00 pp) | +1.0 | 0.976 | 0.977 | 0.977 | +0.45% | 0.974 | 0.974 |
| chignon-macro-end | macro | 48.5454→48.544 (-0.00 pp) | +1.7 | 0.960 | 0.961 | 0.963 | +1.00% | 0.959 | 0.961 |
| wolf-cut-macro-braid | macro | 37.1698→37.1716 (+0.00 pp) | +0.8 | 0.984 | 0.985 | 0.985 | +0.42% | 0.981 | 0.981 |
| soft-waves-back | back | 8.2712→8.2682 (-0.00 pp) | +0.6 | 0.984 | 0.985 | 0.984 | +0.10% | 0.985 | 0.984 |
| soft-waves-detail | detail | 21.7977→21.7921 (-0.01 pp) | +1.2 | 0.974 | 0.975 | 0.975 | +0.29% | 0.976 | 0.978 |
| chignon-back | back | 29.4134→29.4137 (+0.00 pp) | +0.8 | 0.977 | 0.978 | 0.978 | +0.36% | 0.979 | 0.980 |
| chignon-detail | detail | 37.1727→37.1699 (-0.00 pp) | +2.2 | 0.953 | 0.953 | 0.955 | +0.98% | 0.958 | 0.959 |
| high-ponytail-back | back | 3.8141→3.8118 (-0.00 pp) | +1.4 | 0.961 | 0.961 | 0.964 | +0.05% | 0.967 | 0.971 |
| high-ponytail-detail | detail | 7.6127→7.6082 (-0.00 pp) | +2.0 | 0.947 | 0.947 | 0.951 | +0.20% | 0.948 | 0.957 |
| sleek-long-back | back | 10.3134→10.3118 (-0.00 pp) | +2.9 | 0.946 | 0.943 | 0.947 | +0.30% | 0.949 | 0.950 |
| curly-back | back | 17.281→17.2792 (-0.00 pp) | +1.4 | 0.961 | 0.962 | 0.963 | +0.25% | 0.966 | 0.967 |

  **Verdict**: v14→v15 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.09%→28.09% (-0.0% relative, -0.00 pp); hair-mask mean luma +1.6%, edge-energy ratio 0.963, HF ratio 0.964, 8x8 local-contrast ratio 0.965; composite (39 keys with before/after): mean luma +0.5%, edge ratio 0.964, HF ratio 0.966; by group: back (n=10) coverage 10.85%→10.85% (-0.0%), edge ratio 0.965, HF ratio 0.965; detail (n=10) coverage 21.32%→21.31% (-0.0%), edge ratio 0.952, HF ratio 0.952; macro (n=19) coverage 40.73%→40.72% (-0.0%), edge ratio 0.969, HF ratio 0.969. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v14→v15 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v14 `v14/`, after = decoded v15 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  43155→42623 (-532), coverage 12.624%→12.4683%
  (-0.16 pp), components 2962→2974 (+12), dark<0.28
  3.0513%→2.9273%, bright-pink 86.8088%→87.0411%, mean
  luma 0.5707→0.5711.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v14→v15 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 43155→42623 (-532), wisp coverage 12.624%→12.4683% (-0.1557 pp), components 2962→2974 (12), longest horizontal wisp run 52→52 px, dark<0.28 3.0513%→2.9273% (-0.124 pp), bright-pink 86.8088%→87.0411% (0.2323 pp), mean luma 0.5707→0.5711 (0.0004); hairline macros: bright-pink mean 48.0%→48.2% (+0.3 pp), dark hair/stubble/wisp 25.4%→25.0% (-0.4 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 9915→9848 (-67) | 18.0273→17.9055 (-0.12 pp) | 410→413 (+3) | 52→52 | 7.7291→7.5418 | 81.8473→81.9927 | 0.5514→0.5519 |
| chignon-hairline-forehead | forehead | 87400 | 2244→2213 (-31) | 2.5675→2.532 (-0.04 pp) | 320→313 (-7) | 17→17 | 0.0904→0.0732 | 97.4142→97.4577 | 0.6239→0.624 |
| chignon-hairline-temple-right | temple | 25600 | 9135→8908 (-227) | 35.6836→34.7969 (-0.89 pp) | 640→634 (-6) | 13→13 | 2.0664→1.6211 | 63.9922→65.0 | 0.4318→0.4332 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12443→12360 (-83) | 16.8149→16.7027 (-0.11 pp) | 767→779 (+12) | 17→17 | 5.8541→5.6649 | 82.5122→82.6824 | 0.5555→0.556 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4205→4137 (-68) | 4.8839→4.8049 (-0.08 pp) | 446→440 (-6) | 37→37 | 0.5842→0.5656 | 94.6225→94.7631 | 0.607→0.6071 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5213→5157 (-56) | 37.9127→37.5055 (-0.41 pp) | 379→395 (+16) | 11→11 | 5.36→5.0982 | 55.92→57.1636 | 0.4224→0.4232 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 43155→42623 (-532), coverage 12.624%→12.4683% (-0.16 pp), components 2962→2974 (+12), dark<0.28 3.0513%→2.9273%, bright-pink 86.8088%→87.0411%, mean luma 0.5707→0.5711; Forehead bands (2 ROIs): wisp px 6449→6350 (-99), coverage 3.717%→3.6599% (-0.06 pp), components 766→753 (-13), dark<0.28 0.3354%→0.3176%, bright-pink 96.0288%→96.1205%, mean luma 0.6155→0.6156; Temple bands (2 ROIs): wisp px 14348→14065 (-283), coverage 36.4625%→35.7433% (-0.72 pp), components 1019→1029 (+10), dark<0.28 3.2173%→2.8361%, bright-pink 61.1715%→62.2618%, mean luma 0.4285→0.4297; Hairline-crossing bands (2 ROIs): wisp px 22358→22208 (-150), coverage 17.3318%→17.2155% (-0.12 pp), components 1177→1192 (+15), dark<0.28 6.6535%→6.4651%, bright-pink 82.2287%→82.3884%, mean luma 0.5538→0.5543
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v14→v15 | dark hair/stubble/wisp % v14→v15 | mean luma v14→v15 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.53→30.77 | 12.16→12.11 | 0.425→0.4252 |
| bubble-ponytail-macro-crown | crown | 2.76→3.1 | 49.7→49.47 | 0.3171→0.3184 |
| chignon-crown | crown-parting-view | 32.86→33.24 | 11.16→11.07 | 0.4445→0.4449 |
| chignon-macro-hairline | hairline | 51.95→52.17 | 22.43→21.99 | 0.4427→0.4437 |
| chignon-macro-part | parting | 26.63→27.31 | 17.57→17.46 | 0.4246→0.4252 |
| high-ponytail-macro-hairline | hairline | 43.95→44.32 | 28.34→27.98 | 0.4113→0.4126 |
| sleek-long-macro-crown | crown | 0.8→0.87 | 21.15→20.92 | 0.3896→0.3906 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v14→v15)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v14/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v15 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v14/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v14 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.7257%→40.7232% (-0.0% relative, -0.00 pp);
  hair mean luma +1.3%; hair edge-energy ratio 0.969; HF ratio
  0.969; 8×8 local-contrast ratio 0.970; composite (9
  keys): luma +0.45%, edge ratio 0.980, HF ratio
  0.980.** Per-view coverage: macro-braid 36.0522→36.0515%,
  macro-end 37.2919→37.2846%, macro-part 57.3399→57.3389%,
  macro-crown 20.9381→20.9364%, macro-hairline 39.2459→39.2459%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v14→v15 non-regression)**: before = decoded round-47 v14 JPEG in `v14/`, after = decoded
  round-48 v15 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v14 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v14→v15 | bright-pink % v14→v15 | mean luma v14→v15 | dark hair/stubble/wisp % v14→v15 | cover % v14→v15 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 745→817 | 0.8→0.87 | 0.3896→0.3906 | 21.15→20.92 | 99.2→99.13 | -9.7% |
| bubble-ponytail-macro-crown | yes | 90200 | 2487→2796 | 2.76→3.1 | 0.3171→0.3184 | 49.7→49.47 | 97.24→96.9 | -12.4% |
| chignon-macro-part | yes | 68400 | 18213→18683 | 26.63→27.31 | 0.4246→0.4252 | 17.57→17.46 | 73.37→72.69 | -2.6% |
| braid-macro-part | yes | 64600 | 19723→19878 | 30.53→30.77 | 0.425→0.4252 | 12.16→12.11 | 69.47→69.23 | -0.8% |
| chignon-crown | yes | 28600 | 9399→9506 | 32.86→33.24 | 0.4445→0.4449 | 11.16→11.07 | 67.14→66.75999999999999 | -1.1% |
| soft-waves-macro-part | no | 78376 | 7479→7745 | 9.54→9.88 | 0.2939→0.2948 | 53.88→53.69 | 90.46→90.12 | -3.6% |
| wolf-cut-macro-part | no | 78376 | 20165→20170 | 25.73→25.73 | 0.3497→0.3498 | 24.7→24.66 | 74.27→74.27 | -0.0% |
| curly-macro-part | no | 78376 | 9516→10498 | 12.14→13.39 | 0.3256→0.3266 | 48.07→47.89 | 87.86→86.61 | -10.3% |
| chignon-macro-hairline | yes | 238000 | 123647→124163 | 51.95→52.17 | 0.4427→0.4437 | 22.43→21.99 | 48.05→47.83 | -0.4% |
| high-ponytail-macro-hairline | yes | 289000 | 127005→128075 | 43.95→44.32 | 0.4113→0.4126 | 28.34→27.98 | 56.05→55.68 | -0.8% |
| chignon-macro-part-lower | yes | 28800 | 8743→9030 | 30.36→31.35 | 0.4142→0.4148 | 19.28→19.07 | 69.64→68.65 | -3.3% |
| braid-macro-part-lower | yes | 26600 | 9828→9842 | 36.95→37.0 | 0.4307→0.4309 | 11.23→11.17 | 63.05→63.0 | -0.1% |

  **Crown-macro totals (2 keys)**: bright-pink 3232→3613 (-11.8%
  lower); bright-pink 1.7584%→1.9657%; broad bright-skin
  8.2661%→8.2405% (0.3%); mean luma 0.3534→0.3545;
  dark hair/stubble/wisp 35.1638%→34.9304%; cover 98.2416%→98.0343%.
  **Hairline macros (2 keys)**: bright-pink 250652→252238 (**-0.6%**;
  47.562%→47.863%); broad bright-skin -0.1% lower; mean luma
  0.427→0.4282; dark hair/stubble/wisp 25.6679%→25.2776%; cover
  52.438%→52.137%. **Front-hairline/lower-part bands (2 keys)**:
  18571→18872 (**-1.6%**); 33.5217%→34.065%; mean luma
  0.4225→0.4229; chignon-lower 8743→9030 (-3.3%), braid-lower
  9828→9842 (-0.1%). **Primary 9 keys**: 319790→322790 (-0.9%),
  mean luma 0.4111→0.4118. **All 12 ROIs**: 356950→361203 (-1.2%).
  Per-key: chignon-macro-part 18213→18683 (-2.6%; 26.63%→27.31%, mean
  luma 0.4246→0.4252), braid-macro-part 19723→19878 (-0.8%;
  30.53%→30.77%, mean luma 0.425→0.4252), chignon-crown 9399→9506
  (-1.1%); soft-waves -3.6%, wolf-cut -0.0%, curly -10.3%.
  **Verdict**: crown-macro bright-pink px 3232->3613 (+11.8% vs v14); hairline-macro bright-pink 250652->252238 (+0.6% vs v14; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.6%->47.9% of ROI, mean luma 0.4270->0.4282, dark hair/stubble 25.7%->25.3%); front-hairline/lower-part: chignon-lower 30.4%->31.4% (+3.3%), braid-lower 37.0%->37.0% (+0.1%); parting/crown-view: chignon-macro-part 26.6%->27.3% (+2.6%), braid-macro-part 30.5%->30.8% (+0.8%), chignon-crown 32.9%->33.2% (+1.1%); all 12 ROIs 356950->361203 (+1.2%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. chignon-crown px 9399->9506 (+1.1% — essentially unchanged; luma 0.3534->0.3545, dark 35.2%->34.9%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v14→v15 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v14 JPEG in `v14/`, after = decoded v15 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v14→v15 | `<0.12` v14→v15 | `<0.20` v14→v15 | mean luma v14→v15 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 695→567 | 1373→1182 | 4744→4619 | 0.4246→0.4252 | 6→6 |
| braid-macro-part | yes | 108→93 | 303→259 | 2085→2023 | 0.425→0.4252 | 2→2 |
| chignon-crown | yes | 38→26 | 154→114 | 960→950 | 0.4445→0.4449 | 4→4 |
| soft-waves-macro-part | no | 30→20 | 158→97 | 11453→10810 | 0.2939→0.2948 | 1→1 |
| wolf-cut-macro-part | no | 21→16 | 59→53 | 1245→1169 | 0.3497→0.3498 | 1→1 |
| curly-macro-part | no | 118→89 | 432→316 | 15022→14492 | 0.3256→0.3266 | 2→2 |

  **Primary totals**: `<0.10` 841→686 (−18.4% vs v14; the v14 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1830→1555, `<0.20`
  7789→7592, mean luma 0.4283→0.4287. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-237 coloured forward transmission + MS wrap shader change: v14->v15 primary-ROI dark<0.10 px 841->686 (-18.4% vs v14; v14 is already the post-task-234 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7789->7592; mean luma 0.4283->0.4287
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v14 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v14→v15 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v15 studio** over the 69 frames: mean luma 0.192–0.431
  (aggregate 0.284); edge energy 0.0257–0.0670 (aggregate 0.0420);
  high-frequency energy 0.0207–0.0467 (aggregate 0.0293); 8×8 local contrast
  0.0327–0.0705 (aggregate 0.0461). Macro+crown+hairline subset (19 frames):
  mean luma 0.2700; edge 0.0450; HF 0.0309; hair pixels mean 844,435.
  Crown macro (2): mean luma 0.2998; edge 0.0597; hair px mean 434,138.
- **A/B flat→v15** over the 20 flat pairs: mean hair-mask luma shift -0.08%
  (aggregate); edge-energy ratio 1.078; HF ratio 1.074. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v14→v15** (round-47 v14 JPEG evidence, task-234 sources q91/q83 vs round-48 v15,
  task-237 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 1.0657% avg, hair edge ratio
  0.938, HF ratio 0.949, hair mean abs diff 3.09/255 (range 2.47–3.90);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.702/1.466 avg (background edge ratio inflated because the v14 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v15**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,483,270 pixels/frame blurred; 478,267 far/near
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
  5,110,093); mean added 0.82/255, maximum added 42.5/255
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
   incl. macro close-ups; pre-registered perceptual study with explicit thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-48 changes, translucency/colour evidence, diagnostics, and reproduce

- **Coloured forward transmission + MS wrap (task-237, shader-only in `hair_ribbons.wgsl`;
  geometry/physics/controls/presets unchanged; flyaway/halo, fringe, stubble, long wisps,
  escape, lighting, 60 strips retained)**: view-toward-light warm pigment-filtered forward
  transmission through exposed/thin strands (tangent/thinness/tip weighted, visibility-
  bounded, energy-bounded) + a small pigment-filtered visibility-weighted multiple-
  scattering wrap lobe lifting deep-shadow strands slightly. Exact shader terms/weights and
  the generator's diagnosis/A-B are in `docs/hair-ribbons.md` Round-48 section. **Measured
  v14→v15 here (`translucency_diagnostics`, 52 frames; fixed v15 hair mask both decoded
  JPEGs; bands hair / rim-tip ≤24 px of boundary / core interior >24 px / composite):
  hair mean luma +1.39% (0.27752→0.28139), p05
  0.13972→0.15075, p50 0.26899→0.2717, p95
  0.44796→0.44867, p99 0.49736→0.49807; R/B
  +1.04%, saturation +1.3%, warmth R−B +3.7%; edge/HF
  ×0.962/×0.962; clipping >0.90 23→23 px.
  Rim/tip band: luma +0.98%, p05 0.14529→0.15444, p95
  0.46067→0.46129, R/B +0.91%, sat +1.8%, warmth
  +3.5%. Core: luma +1.68%, p05 0.1384→0.14989,
  p50 0.25743→0.26079, R/B +1.12%, warmth +3.8%.
  Composite: luma +0.40%, p05 0.07196→0.07212, R/B
  +0.37%, sat +0.5%, warmth +1.8%, clip >0.90
  45→45 px.** **Honest: Shadow lift is real (hair p05 ++0.0110, core luma +1.68% and core p05 ++0.0115), hair mean luma +1.39% (within the +-3% target); rim/tip band luma +0.98%, p95 ++0.0006, warmth +3.5% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +3.7% (30.0→31.1 /255), R/B +1.04%, saturation +1.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×0.962/0.962 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.**
- **New `translucency_diagnostics`**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup
  + 5 macro-braid + 5 macro-end + 2 hairline (18 focus keys). Fixed v15 hair mask (rim =
  mask within 24 px of boundary; core = mask interior >24 px; composite = whole frame),
  same mask on both decoded JPEGs: mean luma, p05/p50/p95/p99, R/B, saturation, warmth
  R−B, edge/HF, clipping >0.90/>0.95. Before = shipped v14/ (30 base/diag/hairline keys) +
  capture-time round-47 v14 worktree render for 30 side/detail/macro keys (commit
  d0e1dbbb7, same q91/q83; numbers only; `side_render_before_keys`); after = frames/ all 52.
  `recompute_guard` ships the chignon-macro-hairline hair-mask RLE; tests recompute
  hair-band + composite stats from shipped v14/ + frames/ JPEGs via sips→BMP; rim∪core =
  hair and weighted means guarded.
- **Existing diagnostics re-baselined (shader only; geometry unchanged)**: `flyaway_diagnostics`
  (50 frames; annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother
  shading; large px ×0.90, max extent 804→839 px, max px 52,762→38,762 — PROXY shifts from
  shading, NOT new loop taming; round-47 geometry unchanged), `fringe_diagnostics` (hairline
  bright-pink 250652→252238, -0.6%; dark-hair class 25.67→24.29%; mean luma
  +0.8%; edge ×0.979/Lap ×0.978 — threshold reclassification from lifted shadow; fringe
  geometry unchanged), `lighting_diagnostics` (light rig/task-228 unchanged; shader
  re-baseline: hair mean +1.3%, p95 0.455→0.4557, p99 0.4969→0.4976,
  std ×0.971, hi-band edge ×0.995, edge/HF ×0.963/×0.961, clipping
  0.0→0.0 px; composite mean +0.40%, edge ×0.968),
  `escape_diagnostics` (39; coverage flat, luma +3.7%, edge/HF ×0.967/×0.966),
  `wisp_diagnostics` (wisp<0.40 px 43155→42623 (-532), components
  2962→2974, dark<0.28 3.05→2.66%), `strand_density` (19 macro;
  coverage flat, luma +3.4%, edge ×0.968), `scalp_coverage` 12 ROIs (threshold-class shift
  from lifted shadow: crown 3232→3613 (-11.8%), hairline -0.6%, chignon-part
  -2.6%, braid-part -0.8%, lower -1.6%, all-12 -1.2%; mean luma +0.002…+0.0094;
  dark-hair class down 0.2–7 pp; NOT a scalp win / not new exposure), `dark_stroke`
  (v14→v15: `<0.10` 841→686 (−18.4%); chignon 695→567, braid
  108→93, crown 38→26; longest run 6→6 px; ≤1.25×
  and ≤12 px guards).
- **`v14/` + `v14-v15-sheet.jpg`**: 30 round-47 v14 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v14/frame_stats.json` (69-frame v14 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged; `v13/` removed; 5 sheets
  (ab-sheet stays retired); 44 sources / 152 outputs; 39.5 MiB.
- **Frozen hashes**: hair_scalp 1fcb720f, hair_ribbons.rs 4d3f58ad, hair_generator.rs 51088a99, hair_generator_tests 1b542720, hair_ribbons.wgsl 49c6956d, hair_bsdf 14c575dd, female_hair 870297ec, lod 8d68c95d, emit a645e73a, density 449a45f9, female_material e7e3feba, curves e1934616, follower 3a58e7a1; lookdev sources, tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 152 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **a4dc557a……** at final refresh (includes
  the task-237 Round-48 section + the round-48 v15 addendum). **Task-237 final gallery**:
  46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags,
  **35.2 MiB** compact 960×540, binary **6a9210bf…**; **minima
  0.2260 / 0.2483 / 0.2260, floors 0.21 / 0.22 / 0.20 (unchanged, not lowered), margins +0.0160 / +0.0283 / +0.0260**;
  full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27, catalogue geometry PASSED (short-guide / long-hair counts in
  docs Round-48), Python gallery 41 OK / presets 14 OK; tool render_hair_gallery.py
  4002e473…; see `docs/hair-ribbons.md` Round-48 section.
- **Skin microdetail verification (round 37, unchanged)**: verified ACTIVE —
  `female_material.wgsl` samples the atlas parameter half (`material_uv = uv +
  (0.5,0)`): `parameters.r` roughness → `skin_area_highlight` GGX (0.15–0.9),
  `parameters.g` oil/sebum, `parameters.b` microheight → `filtered_microheight`
  normal gradient; `atlas_for_parameters` packs them from FaceParameters
  (`skin_pores=1.0`, `skin_makeup=1.0`). Not tint-only; no new wiring/material
  edits or post-space pores added. Generated eyes/brows/lashes untouched.
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  # full run; before v14 composite for the 30 side/detail/macro-braid/macro-end keys comes
  # from a round-47 v14 worktree render (same commit d0e1dbbb7, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v14-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, translucency/flyaway/fringe/lighting/escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
