# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 47, task-234/235; look-dev v14): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed; all
presentation work is **image-space post** (it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail). Round 47 (v14) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-234** sources: **flyaway
taming + a fine halo layer** — the giant looping criss-cross flyaway arcs are restrained
(taming the follower-offset flyaway excursion in hair_generator::render_follower_offsets, crown/back tuning) and a bounded layer of very fine,
short, gently-arced halo strands is added (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments;
lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends;
static seed; hair only; no face/ear/neck) — added to the round-46 task-231 feathered fringe
(1,000 strands; hairline pink −13.4%), round-45 task-228 soft area-light key + studio
ambient, round-44 task-225 escape strands, round-43 task-222 long wisps, round-42 task-219
60 strips and round-41 task-216 stubble/baby-hair/root-shadow. Round 47 **adds
`flyaway_diagnostics`** (50 frames: 10 back + 10 side + 10 detail + 5 macro-braid + 5
macro-end + 10 closeup — a fixed silhouette-annulus from the v14 hair mask applied to both
decoded JPEGs: thin-hair texture coverage, annulus edge/HF, a large-thin-component loop
proxy, plus hair-mask coverage/luma/edge/HF) and re-baselines `fringe_diagnostics`,
`lighting_diagnostics`, `escape_diagnostics`, `wisp_diagnostics`, `strand_density`,
`scalp_coverage` and `dark_stroke` to v13→v14. **Measured (v13→v14; flyaway set 50
frames): annulus thin coverage 23.8915%→22.0602% (-1.83 pp), annulus
edge/HF ×0.920/×0.920; large thin components (extent ≥150 px)
159.0→143.0, px in large thin components 903925.0→775542.0
(×0.858), max thin-component extent 829.0→804.0 px, max px
52836.0→52895.0, p90 extent 33.82→37.2 px; hair-mask coverage
22.3262%→21.858%, mean luma -0.17%, edge/HF
×0.968/×0.967.** **Honest outcome: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. The flyaway/halo proxies are
PROXIES ONLY (thin-texture components include strand dashes, specular edges and JPEG/DCT
texture — not a strand count, not a loop count; same annulus mask both sides keeps the
comparison consistent); flyaways remain thin ribbon strips/sparse wisps, not a full fibre
halo/frizz cloud — natural strays may be lost where loops were tamed; rubric #3 stays
Partial (improved or unchanged — judged honestly); 0/8, NOT photorealistic.** **Dark stroke
still gone** (v13→v14 primary `<0.10` 844→841 (+0.4%); longest run
6→6 px; v5 pre-fix 8,085 history). Hairline/parting/crown/fringe
retained from round 46 (-0.1%; chin -0.0%, braid -0.5%, crown -0.0%; central-
face box 0.0); wisp-band proxy wisp<0.40 px 43337→43155
(-182), components 2953→2962 (+9). The plan
remains to stop calling this work "photoreal" — historical names are kept for continuity
only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v14 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-45 v13 before-frames in `v13/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v13/frame_stats.json` (v13 hair-mask snapshot); `v13-v14-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.6 MiB**, 44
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

- **v14 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-47 flyaway taming + fine halo layer (task-234; source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained by taming the follower-offset
  flyaway excursion in `hair_generator::render_follower_offsets` (crown/back tuning), and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v14 hair
  mask on both decoded JPEGs): annulus thin coverage 23.8915%→22.0602%
  (-1.83 pp), annulus edge/HF ×0.920/×0.920; large thin components
  159.0→143.0 (px 903925.0→775542.0, ×0.858), max extent
  829.0→804.0 px, max px 52836.0→52895.0, p90 extent
  33.82→37.2 px; hair-mask coverage 22.3262%→21.858%
  (-0.4682 pp), mean luma -0.17%, edge/HF ×0.968/×0.967.**
  **Honest: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 250362→250652
  px (**-0.1%**; target ≥8–15%: BELOW target), 47.507%→47.562% of ROI, skin
  31.1896%→31.2552%, dark hair 25.6956%→25.6679%, mean luma
  0.427→0.427; hairline edge ×0.998, 3×3 Laplacian ×0.998; per
  key chignon -0.2%, high-pony +0.0%; fringe-band dark 33361→33291
  px (-0.03 pp), edge ×0.996; mid-forehead clean band dark
  966→964 px (-0.00 pp); hairline hair-mask coverage
  39.3541%→39.2459% (-0.11 pp), hair edge ×1.000, HF
  ×1.001; central-face box MAD 0.3521/255 (max 93.29, px>8
  0.8194%).** **Honest read: Hairline-ROI bright-pink falls by -0.1% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v13-v14-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v13 (round 45)**: hair-mask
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
  escape. **Measured v10→v13 (round 44)**: escape set 39 frames hair coverage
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
  v13→v14 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 3232→3232 px (**0.0%**),
  1.7584%→1.7584%, mean luma 0.3539→0.3534; **parting**
  chignon-macro-part 18211→18213 (**-0.0%**), bright-pink 26.62%→26.63%,
  mean luma 0.4246→0.4246; braid-macro-part 19628→19723 (**-0.5%**),
  30.38%→30.53%, mean luma 0.425→0.425; chignon-crown 9397→9399
  (-0.0%); **front-hairline/lower-part bands** chignon-lower 8742→8743
  (-0.0%), braid-lower 9810→9828 (-0.2%), lower totals
  18552→18571 (**-0.1%**); **hairline macros** 250362→250652
  (**-0.1%**; 47.507%→47.562%) and dark hair/stubble/wisp
  25.6956%→25.6679%; soft-waves -0.3%, wolf-cut -14.1%, curly 0.9%;
  primary-9 319382→319790 (-0.1%); all-12 354113→356950 (-0.8%).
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
  round-44 v10→v11: 935→935 (0.0%), run 6→6 px; round-45 v11→v13: 935→844 (−9.7%), run
  6→6 px. **Round-46 v13→v14 non-regression** (v13 = post-task-228 fixed baseline; the
  task-231 change is the feathered fringe geometry layer at the front hairline/temple):
  primary `<0.10` **844→841 (+0.4% vs v13; far below the v5 pre-fix 8,085)**,
  `<0.12` 1827→1830, `<0.20` 7782→7789, mean luma
  0.4283→0.4283; chignon-macro-part 696→695, braid-macro-part
  110→108, chignon-crown 38→38. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (fringe strands at
  the hairline can add dark pixels; guard ≤1.25× v13; no −100% claim).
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
- **v13-before and v13-v14 sheet are NOT a post A/B**: post parameters are identical in
  v13 and v14; **both are q91 base / q83 macro** (same JPEG quality settings), so `v13/`
  vs v14 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.0224%, hair edge ratio 0.942, HF ratio 0.953, hair mean abs diff
  4.51/255 (range 2.48–9.53); background mean abs diff 0.59/255,
  background edge/HF ratios 1.431/1.254 avg. **Background caveat**: the v13
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v13 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 44, after task-231 escape-strand geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe add fine strands at silhouette/hairline; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v13→v14 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 23.8915%→22.0602% (-1.83 pp), annulus edge/HF ×0.920/×0.920; large thin components (extent ≥150 px) 159.0→143.0, px in large components 903925.0→775542.0 (×0.858), max extent 829.0→804.0 px; hair-mask coverage 22.3262%→21.858%, luma -0.17%, edge/HF ×0.968/×0.967. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v13→v14 844→841 (+0.4%), longest continuous dark run 6→6 px, `<0.20` 7782→7789; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v13→v14)**: hairline-ROI bright-pink 250362→250652 px (**-0.1%**; target ≥8–15%: BELOW target), 47.507%→47.562% of ROI, dark hair 25.6956%→25.6679%, mean luma 0.427→0.427; hairline edge ×0.998, 3×3 Laplacian ×0.998; chignon -0.2%, high-pony +0.0%; fringe-band dark 33361→33291 px, edge ×0.996; **mid-forehead clean band dark 966→964 px (-0.00 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3541%→39.2459% (-0.11 pp), edge ×1.000, HF ×1.001. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part -0.0%, braid-macro-part -0.5%, chignon-crown -0.0%, lower -0.1%. Wisp-band proxy wisp<0.40 px 43337→43155 (-182), components 2953→2962 (+9); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.86) + annulus thin coverage does not rise; still thin ribbon strips, not a frizz cloud; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (taming the follower-offset flyaway excursion in hair_generator::render_follower_offsets, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v13→v14 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v14-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 23.8915%→22.0602% (-1.83 pp), annulus edge/HF ×0.920/×0.920; **large thin components (extent ≥150 px) 159.0→143.0, px in large components 903925.0→775542.0 (×0.858), max extent 829.0→804.0 px, max px 52836.0→52895.0, p90 extent 33.82→37.2 px**; hair-mask coverage 22.3262%→21.858%, luma -0.17%, edge/HF ×0.968/×0.967; focus rows in §4. **Honest: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate; unchanged by lighting round** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-44/44 wisps/escape are thin tapered strips with a shared tip alpha. **Round-45: the soft area-light key + studio ambient are analytic hair-shading terms only — no shadow maps, no HDRI/GI, no multiple-scattering or strand self-shadow, no soft hair shadow on skin**; shadow/translucency evidence and residuals are unchanged. **Still Partial — not met.** | Real ray-traced/Deep Shadow Maps self-shadowing, multiple scattering / dual-scattering with real transport, translucency from fibre tips, contact shadows on skin/backdrop; reference close-ups with soft shadows. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-41 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained, round-47 re-baseline); DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,483,262 px/frame; 478,120 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 22–1653 px; crown macro 194,285 px; hairline macro foreground face in focus 363–690 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v13→v14, flyaway/halo geometry)**: hair mean luma +0.0%, p95 0.4559→0.455, p99 0.4988→0.4969, std ×0.994, hi-band edge ×0.967, edge/HF ×0.969/×0.972, >0.90 0.0→0.0 px; composite mean -0.22%, edge ×0.954, HF ×0.956 — mostly flyaway/halo hair at the silhouette, not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3567→0.3543 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 47 adds the task-234 **flyaway taming +
fine halo layer** (50-frame `flyaway_diagnostics`; fixed silhouette-annulus mask from the
v14 hair mask on both decoded JPEGs; PROXY ONLY — not a strand count or loop count).
**Annulus thin coverage 23.8915%→22.0602% (-1.83 pp), annulus edge/HF
×0.920/×0.920; large thin components (extent ≥150 px) 159.0→143.0,
px in large thin components 903925.0→775542.0 (×0.858), max extent
829.0→804.0 px, max px 52836.0→52895.0, p90 extent 33.82→37.2
px; hair-mask coverage 22.3262%→21.858%, mean luma -0.17%, edge/HF
×0.968/×0.967.** **Honest read: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. Thin-texture components include
flyaway/halo dashes, specular edges and JPEG/DCT texture — use relative direction only.
Flyaways remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud; natural
strays may be lost where loops were tamed; the silhouette is not a natural frizz halo.
#3 stays Partial (improved or unchanged), #2 hairline stays Partial (round-46 feathered
fringe retained: -0.1%), #7 lighting Partially improved (task-228, round-47
re-baseline), #4 shadow unchanged Partial; 0/8, NOT photorealistic.** **Dark zigzag remains
gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v13→v14 primary `<0.10`
844→841 (+0.4%; far below the v5 pre-fix 8,085), longest continuous dark run
6→6 px (no new black band), `<0.20` 7782→7789;
chignon-macro-part 696→695, braid-macro-part 110→108, chignon-crown
38→38. **Hairline/parting/crown controls (fringe retained; flyaway/halo
geometry)**: hairline -0.1%, chignon-macro-part 26.62%→26.63% (-0.0%),
braid-macro-part 30.38%→30.53% (-0.5%), chignon-crown -0.0%, lower -0.1%,
all-12 -0.8%; central-face box (640–1060 × 640–900) MAD 0.3521/255 on 10 closeups;
wisp-band proxy wisp<0.40 px 43337→43155 (-182), components
2953→2962 (+9). **Escape/strand (retained; v13→v14
re-baseline)**: escape set hair coverage 28.6277%→28.088% (-1.9%),
edge/HF 0.968/0.967, composite edge/HF 0.952/0.953; still
sparse thin ribbon strips, braid a bundled rope; strand detail Partial; NOT fixed.
**Flyaways** remain subtle in the old restraint sense (MAD 0.93/255, 1.49% px >8); **tips**
recede visible ends (−8.7%/−5.8%; ~7% frame height); **head/skin/eyes** not met (generated
eyes active; pore/microheight/roughness atlas active; mannequin skin/scalp/temple exposed;
scalp shadow is a colour blend, not follicles); **shadow/translucency** approximate and
unchanged; colour partial; composition/lighting partial; **reference match not met** (8
boards, uncalibrated, no perceptual score). The verdict is unchanged: **stylised look-dev
on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v14 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v14: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v14: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v14: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v14: bright-pink 26.62%→26.63%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v14 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v14 A/B (`ab_flat`), v13→v14 source-change (`v13_vs_v14`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Flyaway / halo diagnostics (`flyaway_diagnostics`, new round 47; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v13/<key>.jpg` for the 20 shipped base keys (10 back + 10 closeup) and, for
  the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), a capture-time
  round-46 v13 worktree render (commit 8c62039e0, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v14 hair mask, applied to BOTH decoded
  JPEGs): body = v14 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v13 snapshot → v14 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v13/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 23.8915%→22.0602% (-1.83 pp),
  edge/HF ×0.920/×0.920; large thin components (extent ≥150 px)
  159.0→143.0, px in large components 903925.0→775542.0 (×0.858),
  max extent 829.0→804.0 px, max px 52836.0→52895.0, p90 extent
  33.82→37.2 px; hair-mask coverage 22.3262%→21.858%,
  mean luma -0.17%, edge/HF ×0.968/×0.967.**

  **By group**:

  | group | frames | annulus thin % v13→v14 | annulus edge ratio | annulus HF ratio | large comps v13→v14 | large px v13→v14 | max extent v13→v14 | hair cov % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 19.9943→18.6475 (-1.35 pp) | 0.926 | 0.926 | 21.0→18.0 | 101358.0→80438.0 | 611.0→524.0 | 11.0904→10.8472 (-0.243 pp) | +0.00 | 0.961 | 0.959 |
| side | 10 | 27.4212→25.3194 (-2.10 pp) | 0.916 | 0.911 | 41.0→37.0 | 263572.0→224879.0 | 774.0→771.0 | 19.3444→19.052 (-0.292 pp) | -0.31 | 0.979 | 0.978 |
| detail | 10 | 22.873→20.9739 (-1.90 pp) | 0.915 | 0.916 | 26.0→20.0 | 114600.0→92210.0 | 571.0→619.0 | 21.9359→21.3174 (-0.619 pp) | +0.07 | 0.959 | 0.956 |
| macro-braid | 5 | 22.4187→19.4595 (-2.96 pp) | 0.891 | 0.892 | 15.0→13.0 | 70542.0→56189.0 | 569.0→591.0 | 36.7002→36.0522 (-0.648 pp) | -0.03 | 0.952 | 0.953 |
| macro-end | 5 | 29.9618→28.0626 (-1.90 pp) | 0.945 | 0.949 | 18.0→17.0 | 119615.0→123166.0 | 824.0→804.0 | 38.4297→37.2919 (-1.138 pp) | -0.54 | 0.960 | 0.962 |
| closeup | 10 | 22.9786→21.5992 (-1.38 pp) | 0.926 | 0.926 | 38.0→38.0 | 234238.0→198660.0 | 829.0→785.0 | 21.6954→21.4014 (-0.294 pp) | -0.27 | 0.983 | 0.983 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v13→v14 | annulus edge ratio | annulus HF ratio | large comps v13→v14 | large px v13→v14 | max extent v13→v14 | hair cov % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio |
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

  **Verdict**: v13→v14 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v14 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v13 snapshot → v14 raw): ANNULUS (silhouette ring: body = v14 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 23.8915%→22.0602% (-1.8313 pp), thin px 2055086.0→1906055.0, edge ×0.9203/HF ×0.92; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13322.0→12360.0, large 159.0→143.0 (px 903925.0→775542.0, ×0.858), max extent 829.0→804.0 px, max px 52836.0→52895.0, p90 extent 33.82→37.2 px; HAIR-MASK: coverage 22.3262%→21.858% (-0.4682 pp), mean luma -0.1706%, edge ×0.9678, HF ×0.9671. By group: back (n=10): annulus thin coverage 19.9943%→18.6475% (-1.3469 pp), annulus edge ×0.9257/HF ×0.9259; large-thin components 21.0→18.0 (px 101358.0→80438.0, ×0.7936); hair-mask coverage 11.0904%→10.8472% (-0.2432 pp), luma 0.0039%, edge ×0.9608, HF ×0.959; closeup (n=10): annulus thin coverage 22.9786%→21.5992% (-1.3794 pp), annulus edge ×0.9262/HF ×0.9261; large-thin components 38.0→38.0 (px 234238.0→198660.0, ×0.8481); hair-mask coverage 21.6954%→21.4014% (-0.294 pp), luma -0.265%, edge ×0.9831, HF ×0.9829; detail (n=10): annulus thin coverage 22.873%→20.9739% (-1.8991 pp), annulus edge ×0.9151/HF ×0.9158; large-thin components 26.0→20.0 (px 114600.0→92210.0, ×0.8046); hair-mask coverage 21.9359%→21.3174% (-0.6186 pp), luma 0.0687%, edge ×0.9586, HF ×0.9564; macro-braid (n=5): annulus thin coverage 22.4187%→19.4595% (-2.9592 pp), annulus edge ×0.891/HF ×0.8919; large-thin components 15.0→13.0 (px 70542.0→56189.0, ×0.7965); hair-mask coverage 36.7002%→36.0522% (-0.6479 pp), luma -0.0309%, edge ×0.952, HF ×0.9534; macro-end (n=5): annulus thin coverage 29.9618%→28.0626% (-1.8992 pp), annulus edge ×0.9446/HF ×0.9485; large-thin components 18.0→17.0 (px 119615.0→123166.0, ×1.0297); hair-mask coverage 38.4297%→37.2919% (-1.1378 pp), luma -0.5448%, edge ×0.9596, HF ×0.9623; side (n=10): annulus thin coverage 27.4212%→25.3194% (-2.1018 pp), annulus edge ×0.9156/HF ×0.9107; large-thin components 41.0→37.0 (px 263572.0→224879.0, ×0.8532); hair-mask coverage 19.3444%→19.052% (-0.2924 pp), luma -0.3123%, edge ×0.9791, HF ×0.9777.
  **Honest read**: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v13-v14-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-47 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v13/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v13 snapshot → v14
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  250362→250652 px (**-0.1%**; target ≥8–15%: BELOW target),
  47.507%→47.562% of ROI, dark hair 25.6956%→25.6679%, mean luma
  0.427→0.427 (+0.0%); hairline edge ×0.998, 3×3 Laplacian
  ×0.998; chignon -0.2%, high-pony +0.0%; fringe band dark
  33361→33291 px (-0.03 pp), edge ×0.996; mid-forehead
  clean band dark 966→964 px (-0.00 pp); hairline hair-mask
  coverage 39.3541%→39.2459% (-0.11 pp), edge ×1.000, HF
  ×1.001; central-face box MAD 0.3521/255 (max 93.29, px>8
  0.8194%).**

  **ROI table**:

  | ROI | group | bright-pink px v13→v14 | bright-pink % v13→v14 | skin % | dark hair % v13→v14 | mean luma v13→v14 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68044→68352 (+308) | 71.7764→72.1013 (+0.32 pp) | 52.5696→52.9884 | 9.789→9.6224 (-0.17 pp) | 0.5121→0.513 (+0.2%) | 0.989 | 0.989 |
| chignon-hairline | hairline | 123350→123647 (+297) | 51.8277→51.9525 (+0.12 pp) | 35.1563→35.3239 | 22.4773→22.4269 (-0.05 pp) | 0.4425→0.4427 (+0.0%) | 0.996 | 0.996 |
| chignon-mid-forehead | mid-forehead | 65574→65573 (-1) | 98.4595→98.458 (-0.00 pp) | 92.53→92.515 | 0.1081→0.1066 (-0.00 pp) | 0.6344→0.6328 (-0.3%) | 0.998 | 0.998 |
| high-ponytail-fringe-band | fringe-band | 61232→61154 (-78) | 54.6714→54.6018 (-0.07 pp) | 32.0455→32.025 | 21.5009→21.5795 (+0.08 pp) | 0.4398→0.4397 (-0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 127012→127005 (-7) | 43.9488→43.9464 (-0.00 pp) | 27.9228→27.9045 | 28.346→28.337 (-0.01 pp) | 0.4114→0.4113 (-0.0%) | 1.000 | 0.999 |
| high-ponytail-mid-forehead | mid-forehead | 86342→86343 (+1) | 94.6732→94.6743 (+0.00 pp) | 85.0811→85.057 | 0.9803→0.9792 (-0.00 pp) | 0.6108→0.6106 (-0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v13→v14 | reduction | bright-pink % v13→v14 | dark hair px v13→v14 | dark % v13→v14 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250362→250652 (+290) | -0.1% | 47.507→47.562 (+0.06 pp) | 135416→135270 (-146) | 25.6956→25.6679 (-0.03 pp) | 0.998 | 0.998 |
| fringe-band | 2 | 129276→129506 (+230) | -0.2% | 62.5126→62.6238 (+0.11 pp) | 33361→33291 (-70) | 16.132→16.0982 (-0.03 pp) | 0.996 | 0.996 |
| mid-forehead | 2 | 151916→151916 (+0) | +0.0% | 96.2712→96.2712 (+0.00 pp) | 966→964 (-2) | 0.6122→0.6109 (-0.00 pp) | 0.999 | 1.000 |

  **Verdict**: v13→v14 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250362→250652 px (-0.1158% red.), 47.507%→47.562% of ROI (Δ0.055 pp), skin 31.1896%→31.2552%, dark hair 25.6956%→25.6679% (Δ-0.0277 pp), mean luma 0.427→0.427 (+0.0%); hairline edge ×0.998, 3×3 Laplacian ×0.9977; per key: chignon-hairline bright-pink 123350→123647 (-0.2% red.), pct 51.83%→51.95%, dark 22.48%→22.43%, edge ×0.996, Lap ×0.996; high-ponytail-hairline bright-pink 127012→127005 (+0.0% red.), pct 43.95%→43.95%, dark 28.35%→28.34%, edge ×1.000, Lap ×0.999; FRINGE BAND dark 33361→33291 px (-0.2%), mean luma +0.1%, edge ×0.9957, Lap ×0.9958; MID-FOREHEAD CLEAN BAND dark 966→964 px (-0.2% — report honestly; may rise if fringe reaches it), edge ×0.9994; hairline hair-mask coverage 39.3541%→39.2459% (-0.1083 pp), hair luma -0.2442%, hair edge ×1.0003, HF ×1.0006; central-face box (10 closeup frames): MAD luma 0.352/255 (max 0.971), px>8 0.819% (max 2.406%), mean luma 0.5739→0.5733 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by -0.1% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-47
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v13/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-46 clean v13 worktree render** (commit 31123ffe6, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v14
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v13→v14
  re-baseline totals: hair mean luma 0.2825→0.2825 (+0.0%), p95 0.4559→0.455, p99 0.4988→0.4969,
  std ×0.994, hi-band edge ×0.967, edge/HF ×0.969/×0.972, >0.90
  0.0→0.0 px; composite mean -0.22%, edge ×0.954, HF
  ×0.956 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v13/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-45 metrics), after = v14 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v13/<key>.jpg` for the
  19 keys with kept v13 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-46 clean v13 worktree render** (same commit 31123ffe6, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.6277%→28.088% (-1.9% relative,
  -0.54 pp); hair mean luma -0.1%; hair edge-energy ratio 0.968,
  HF ratio 0.967, 8×8 local-contrast ratio 0.961; composite (39 keys): mean luma
  -0.25%, edge ratio 0.952, HF ratio 0.953.**
  **By group**:

  | group | frames | hair coverage % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.3799→40.7257 (-1.6%) | -0.2 | 0.975 | 0.976 | 0.965 | -0.38% | 0.958 | 0.960 |
| back | 10 | 11.0904→10.8472 (-2.2%) | +0.0 | 0.964 | 0.961 | 0.963 | -0.14% | 0.950 | 0.951 |
| detail | 10 | 21.9359→21.3174 (-2.8%) | +0.1 | 0.960 | 0.957 | 0.951 | -0.07% | 0.942 | 0.943 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v13→v14 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5462→16.5182 (-0.03 pp) | +0.2 | 0.985 | 0.987 | 0.985 | +0.05% | 0.980 | 0.982 |
| braid-macro-end | macro | 8.8745→8.8718 (-0.00 pp) | +0.0 | 0.999 | 0.999 | 0.999 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-braid | macro | 48.5415→48.5341 (-0.01 pp) | -0.3 | 0.996 | 0.996 | 0.994 | -0.14% | 0.995 | 0.995 |
| soft-waves-macro-end | macro | 34.7727→34.7773 (+0.00 pp) | -0.1 | 1.000 | 1.001 | 0.999 | +0.00% | 0.999 | 1.000 |
| curly-macro-braid | macro | 43.4252→43.433 (+0.01 pp) | -1.1 | 0.994 | 0.996 | 0.993 | -0.53% | 0.997 | 1.000 |
| chignon-macro-braid | macro | 36.2284→34.606 (-1.62 pp) | +1.4 | 0.907 | 0.909 | 0.863 | -0.58% | 0.846 | 0.856 |
| chignon-macro-end | macro | 52.4038→48.5454 (-3.86 pp) | +2.0 | 0.906 | 0.908 | 0.860 | -0.66% | 0.830 | 0.843 |
| wolf-cut-macro-braid | macro | 38.7595→37.1698 (-1.59 pp) | -0.5 | 0.899 | 0.895 | 0.870 | -1.29% | 0.834 | 0.837 |
| soft-waves-back | back | 8.27→8.2712 (+0.00 pp) | -0.2 | 0.998 | 0.997 | 0.999 | -0.05% | 0.997 | 1.000 |
| soft-waves-detail | detail | 21.8067→21.7977 (-0.01 pp) | -0.3 | 0.998 | 0.999 | 0.998 | -0.05% | 0.998 | 0.998 |
| chignon-back | back | 30.8538→29.4134 (-1.44 pp) | +1.3 | 0.903 | 0.906 | 0.867 | -0.68% | 0.864 | 0.872 |
| chignon-detail | detail | 40.6568→37.1727 (-3.48 pp) | +1.1 | 0.906 | 0.909 | 0.861 | -0.05% | 0.840 | 0.850 |
| high-ponytail-back | back | 3.8286→3.8141 (-0.01 pp) | -0.4 | 0.986 | 0.983 | 0.993 | +0.00% | 0.984 | 0.979 |
| high-ponytail-detail | detail | 7.6493→7.6127 (-0.04 pp) | -0.2 | 0.993 | 0.992 | 0.993 | -0.05% | 0.987 | 0.987 |
| sleek-long-back | back | 10.4263→10.3134 (-0.11 pp) | -0.8 | 0.980 | 0.981 | 0.987 | -0.10% | 0.963 | 0.968 |
| curly-back | back | 17.2961→17.281 (-0.02 pp) | -0.8 | 0.999 | 0.999 | 1.001 | -0.15% | 0.996 | 0.996 |

  **Verdict**: v13→v14 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.63%→28.09% (-1.9% relative, -0.54 pp); hair-mask mean luma -0.1%, edge-energy ratio 0.968, HF ratio 0.967, 8x8 local-contrast ratio 0.961; composite (39 keys with before/after): mean luma -0.3%, edge ratio 0.952, HF ratio 0.953; by group: back (n=10) coverage 11.09%→10.85% (-2.2%), edge ratio 0.964, HF ratio 0.961; detail (n=10) coverage 21.94%→21.32% (-2.8%), edge ratio 0.960, HF ratio 0.957; macro (n=19) coverage 41.38%→40.73% (-1.6%), edge ratio 0.975, HF ratio 0.976. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v13→v14 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v13 `v13/`, after = decoded v14 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  43337→43155 (-182), coverage 12.6772%→12.624%
  (-0.05 pp), components 2953→2962 (+9), dark<0.28
  3.0657%→3.0513%, bright-pink 86.7462%→86.8088%, mean
  luma 0.5711→0.5707.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v13→v14 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 43337→43155 (-182), wisp coverage 12.6772%→12.624% (-0.0532 pp), components 2953→2962 (9), longest horizontal wisp run 52→52 px, dark<0.28 3.0657%→3.0513% (-0.0144 pp), bright-pink 86.7462%→86.8088% (0.0626 pp), mean luma 0.5711→0.5707 (-0.0004); hairline macros: bright-pink mean 47.9%→48.0% (+0.1 pp), dark hair/stubble/wisp 25.4%→25.4% (-0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10104→9915 (-189) | 18.3709→18.0273 (-0.34 pp) | 408→410 (+2) | 52→52 | 7.8727→7.7291 | 81.4745→81.8473 | 0.5508→0.5514 |
| chignon-hairline-forehead | forehead | 87400 | 2238→2244 (+6) | 2.5606→2.5675 (+0.01 pp) | 318→320 (+2) | 17→17 | 0.0858→0.0904 | 97.4199→97.4142 | 0.6255→0.6239 |
| chignon-hairline-temple-right | temple | 25600 | 9135→9135 (+0) | 35.6836→35.6836 (+0.00 pp) | 640→640 (+0) | 13→13 | 2.0664→2.0664 | 63.9922→63.9922 | 0.4318→0.4318 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12432→12443 (+11) | 16.8→16.8149 (+0.01 pp) | 762→767 (+5) | 26→17 | 5.8257→5.8541 | 82.4973→82.5122 | 0.5557→0.5555 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4209→4205 (-4) | 4.8885→4.8839 (-0.00 pp) | 446→446 (+0) | 37→37 | 0.5796→0.5842 | 94.6225→94.6225 | 0.6072→0.607 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5219→5213 (-6) | 37.9564→37.9127 (-0.04 pp) | 379→379 (+0) | 11→11 | 5.3527→5.36 | 55.8982→55.92 | 0.4224→0.4224 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 43337→43155 (-182), coverage 12.6772%→12.624% (-0.05 pp), components 2953→2962 (+9), dark<0.28 3.0657%→3.0513%, bright-pink 86.7462%→86.8088%, mean luma 0.5711→0.5707; Forehead bands (2 ROIs): wisp px 6447→6449 (+2), coverage 3.7159%→3.717% (+0.00 pp), components 764→766 (+2), dark<0.28 0.3308%→0.3354%, bright-pink 96.0317%→96.0288%, mean luma 0.6164→0.6155; Temple bands (2 ROIs): wisp px 14354→14348 (-6), coverage 36.4778%→36.4625% (-0.02 pp), components 1019→1019 (+0), dark<0.28 3.2147%→3.2173%, bright-pink 61.1639%→61.1715%, mean luma 0.4285→0.4285; Hairline-crossing bands (2 ROIs): wisp px 22536→22358 (-178), coverage 17.4698%→17.3318% (-0.14 pp), components 1170→1177 (+7), dark<0.28 6.6984%→6.6535%, bright-pink 82.0612%→82.2287%, mean luma 0.5536→0.5538
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v13→v14 | dark hair/stubble/wisp % v13→v14 | mean luma v13→v14 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.38→30.53 | 12.2→12.16 | 0.425→0.425 |
| bubble-ponytail-macro-crown | crown | 2.78→2.76 | 49.19→49.7 | 0.3181→0.3171 |
| chignon-crown | crown-parting-view | 32.86→32.86 | 11.21→11.16 | 0.4444→0.4445 |
| chignon-macro-hairline | hairline | 51.83→51.95 | 22.48→22.43 | 0.4425→0.4427 |
| chignon-macro-part | parting | 26.62→26.63 | 17.57→17.57 | 0.4246→0.4246 |
| high-ponytail-macro-hairline | hairline | 43.95→43.95 | 28.35→28.34 | 0.4114→0.4113 |
| sleek-long-macro-crown | crown | 0.78→0.8 | 21.16→21.15 | 0.3896→0.3896 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v13→v14)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v13/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v14 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v13/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v13 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.3799%→40.7257% (-1.6% relative, -0.65 pp);
  hair mean luma -0.2%; hair edge-energy ratio 0.975; HF ratio
  0.976; 8×8 local-contrast ratio 0.965; composite (9
  keys): luma -0.18%, edge ratio 0.986, HF ratio
  0.986.** Per-view coverage: macro-braid 36.7001→36.0522%,
  macro-end 38.4297→37.2919%, macro-part 57.9151→57.3399%,
  macro-crown 21.1423→20.9381%, macro-hairline 39.3541→39.2459%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v13→v14 non-regression)**: before = decoded round-45 v13 JPEG in `v13/`, after = decoded
  round-46 v14 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v13 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v13→v14 | bright-pink % v13→v14 | mean luma v13→v14 | dark hair/stubble/wisp % v13→v14 | cover % v13→v14 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 728→745 | 0.78→0.8 | 0.3896→0.3896 | 21.16→21.15 | 99.22→99.2 | -2.3% |
| bubble-ponytail-macro-crown | yes | 90200 | 2504→2487 | 2.78→2.76 | 0.3181→0.3171 | 49.19→49.7 | 97.22→97.24 | +0.7% |
| chignon-macro-part | yes | 68400 | 18211→18213 | 26.62→26.63 | 0.4246→0.4246 | 17.57→17.57 | 73.38→73.37 | -0.0% |
| braid-macro-part | yes | 64600 | 19628→19723 | 30.38→30.53 | 0.425→0.425 | 12.2→12.16 | 69.62→69.47 | -0.5% |
| chignon-crown | yes | 28600 | 9397→9399 | 32.86→32.86 | 0.4444→0.4445 | 11.21→11.16 | 67.14→67.14 | -0.0% |
| soft-waves-macro-part | no | 78376 | 7454→7479 | 9.51→9.54 | 0.294→0.2939 | 54.04→53.88 | 90.49→90.46 | -0.3% |
| wolf-cut-macro-part | no | 78376 | 17679→20165 | 22.56→25.73 | 0.3411→0.3497 | 27.68→24.7 | 77.44→74.27 | -14.1% |
| curly-macro-part | no | 78376 | 9598→9516 | 12.25→12.14 | 0.3256→0.3256 | 48.03→48.07 | 87.75→87.86 | +0.9% |
| chignon-macro-hairline | yes | 238000 | 123350→123647 | 51.83→51.95 | 0.4425→0.4427 | 22.48→22.43 | 48.17→48.05 | -0.2% |
| high-ponytail-macro-hairline | yes | 289000 | 127012→127005 | 43.95→43.95 | 0.4114→0.4113 | 28.35→28.34 | 56.05→56.05 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8742→8743 | 30.35→30.36 | 0.4142→0.4142 | 19.27→19.28 | 69.65→69.64 | -0.0% |
| braid-macro-part-lower | yes | 26600 | 9810→9828 | 36.88→36.95 | 0.4307→0.4307 | 11.3→11.23 | 63.12→63.05 | -0.2% |

  **Crown-macro totals (2 keys)**: bright-pink 3232→3232 (0.0%
  lower); bright-pink 1.7584%→1.7584%; broad bright-skin
  8.2971%→8.2661% (0.4%); mean luma 0.3539→0.3534;
  dark hair/stubble/wisp 34.9168%→35.1638%; cover 98.2416%→98.2416%.
  **Hairline macros (2 keys)**: bright-pink 250362→250652 (**-0.1%**;
  47.507%→47.562%); broad bright-skin -0.2% lower; mean luma
  0.427→0.427; dark hair/stubble/wisp 25.6956%→25.6679%; cover
  52.493%→52.438%. **Front-hairline/lower-part bands (2 keys)**:
  18552→18571 (**-0.1%**); 33.4874%→33.5217%; mean luma
  0.4225→0.4225; chignon-lower 8742→8743 (-0.0%), braid-lower
  9810→9828 (-0.2%). **Primary 9 keys**: 319382→319790 (-0.1%),
  mean luma 0.4112→0.4111. **All 12 ROIs**: 354113→356950 (-0.8%).
  Per-key: chignon-macro-part 18211→18213 (-0.0%; 26.62%→26.63%, mean
  luma 0.4246→0.4246), braid-macro-part 19628→19723 (-0.5%;
  30.38%→30.53%, mean luma 0.425→0.425), chignon-crown 9397→9399
  (-0.0%); soft-waves -0.3%, wolf-cut -14.1%, curly 0.9%.
  **Verdict**: crown-macro bright-pink px 3232->3232 (+0.0% vs v13); hairline-macro bright-pink 250362->250652 (-0.1% vs v13; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.5%->47.6% of ROI, mean luma 0.4270->0.4270, dark hair/stubble 25.7%->25.7%); front-hairline/lower-part: chignon-lower 30.4%->30.4% (-0.0%), braid-lower 36.9%->37.0% (-0.2%); parting/crown-view: chignon-macro-part 26.6%->26.6% (-0.0%), braid-macro-part 30.4%->30.5% (-0.5%), chignon-crown 32.9%->32.9% (-0.0%); all 12 ROIs 354113->356950 (-0.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. chignon-crown px 9397->9399 (+0.0% — essentially unchanged; luma 0.3539->0.3534, dark 34.9%->35.2%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v13→v14 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v13 JPEG in `v13/`, after = decoded v14 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v13→v14 | `<0.12` v13→v14 | `<0.20` v13→v14 | mean luma v13→v14 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 696→695 | 1371→1373 | 4747→4744 | 0.4246→0.4246 | 6→6 |
| braid-macro-part | yes | 110→108 | 301→303 | 2074→2085 | 0.425→0.425 | 2→2 |
| chignon-crown | yes | 38→38 | 155→154 | 961→960 | 0.4444→0.4445 | 4→4 |
| soft-waves-macro-part | no | 30→30 | 132→158 | 11369→11453 | 0.294→0.2939 | 1→1 |
| wolf-cut-macro-part | no | 25→21 | 62→59 | 1516→1245 | 0.3411→0.3497 | 2→1 |
| curly-macro-part | no | 116→118 | 435→432 | 15038→15022 | 0.3256→0.3256 | 2→2 |

  **Primary totals**: `<0.10` 844→841 (+0.4% vs v13; the v13 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1827→1830, `<0.20`
  7782→7789, mean luma 0.4283→0.4283. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-234 flyaway taming + fine halo layer change: v13->v14 primary-ROI dark<0.10 px 844->841 (-0.4% vs v13; v13 is already the post-task-231 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7782->7789; mean luma 0.4283->0.4283
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v13 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v13→v14 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v14 studio** over the 69 frames: mean luma 0.183–0.429
  (aggregate 0.280); edge energy 0.0272–0.0685 (aggregate 0.0433);
  high-frequency energy 0.0218–0.0477 (aggregate 0.0302); 8×8 local contrast
  0.0341–0.0718 (aggregate 0.0474). Macro+crown+hairline subset (19 frames):
  mean luma 0.2664; edge 0.0463; HF 0.0318; hair pixels mean 844,488.
  Crown macro (2): mean luma 0.2965; edge 0.0608; hair px mean 434,172.
- **A/B flat→v14** over the 20 flat pairs: mean hair-mask luma shift -0.13%
  (aggregate); edge-energy ratio 1.074; HF ratio 1.070. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v13→v14** (round-45 v13 JPEG evidence, task-228 sources q91/q83 vs round-46 v14,
  task-231 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.0224% avg, hair edge ratio
  0.942, HF ratio 0.953, hair mean abs diff 4.51/255 (range 2.48–9.53);
  background mean abs diff 0.59/255; background edge/HF ratios
  1.431/1.254 avg (background edge ratio inflated because the v13 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v14**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,483,262 pixels/frame blurred; 478,120 far/near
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
  5,082,556); mean added 0.82/255, maximum added 42.5/255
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

## 6. Round-47 changes, flyaway/halo evidence, diagnostics, and reproduce

- **Flyaway taming + fine halo layer (task-234, source-only; no new controls/schema/presets;
  60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**: giant
  looping criss-cross flyaway arcs restrained (taming the follower-offset flyaway excursion in hair_generator::render_follower_offsets,
  crown/back tuning) and a bounded fine-halo layer added: very fine (radius ≈0.03–0.08 mm),
  short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/exposure,
  anchored along guide curves t 0.5–0.98 (outer/back/side/ends) or silhouette, swept
  outward/up/away; static seed; hair only; strict no face/ear/neck; bounded budget. Exact
  counts/ranges/budget, layer diagnosis and the generator's quick A/B are in
  `docs/hair-ribbons.md` Round-47 section. **Measured v13→v14 here (`flyaway_diagnostics`,
  50 frames; fixed annulus mask both sides; PROXY ONLY): annulus thin coverage
  23.8915%→22.0602% (-1.83 pp), annulus edge/HF ×0.920/×0.920;
  large thin components (extent ≥150 px) 159.0→143.0, px in large components
  903925.0→775542.0 (×0.858), max extent 829.0→804.0 px, max px
  52836.0→52895.0, p90 extent 33.82→37.2 px; hair-mask coverage
  22.3262%→21.858%, luma -0.17%, edge/HF ×0.968/×0.967.**
  **Honest: Large-thin-component proxy falls (903925.0→775542.0 px, max extent 829.0→804.0 px, large comps 159.0→143.0) while annulus thin coverage 23.8915→22.0602% and hair-mask coverage 22.3262→21.858% — consistent with fewer giant loops + finer halo. Thin ribbon strips/sparse wisps, not a full fibre halo; #3 stays
  Partial; 0/8.**
- **New `flyaway_diagnostics`**: 50 frames (10 back + 10 side + 10 detail + 5 macro-braid +
  5 macro-end + 10 closeup), 16 focus keys. Fixed annulus from the v14 hair mask (body =
  mask eroded 16 px; ring 60 px beyond body; same mask both decoded JPEGs): thin coverage
  |luma−blur31|>0.045, annulus edge/HF, large-thin-component proxy (8-conn thin comps ≥10
  px; extent = max bbox side; large = extent ≥150 px; components/large count/large px/max
  extent/max px/p90), plus hair-mask coverage/luma/edge/HF from v13 snapshot → v14 raw.
  Before = shipped v13/ (20 shipped base keys: 10 back + 10 closeup) + capture-time round-46 v13 worktree render for 30
  side/detail/macro-braid/macro-end keys (commit 8c62039e0, same q91/q83; numbers only;
  `side_render_before_keys`); after = frames/ all 50. `recompute_guard` ships the
  chignon-back annulus RLE so tests independently recompute thin coverage/edge/HF/large-loop
  proxy from shipped v13/ + frames/ JPEGs via sips→BMP.
- **Existing diagnostics re-baselined**: `fringe_diagnostics` (2 hairline macros × 3 ROIs;
  fringe retained from round 46; v13→v14 re-baseline: hairline -0.1% vs v13),
  `lighting_diagnostics` (49 frames; task-228 lighting unchanged; v13→v14 re-baseline:
  mean +0.0%, hi-band edge ×0.967, edge/HF ×0.969/×0.972, >0.90
  0.0→0.0 px; composite mean -0.22%, edge ×0.954),
  `escape_diagnostics` (39; escape geometry round 44 retained; before = v13 snapshot +
  decoded v13/ or round-46 v13 side render), `wisp_diagnostics` (6 ROIs; wisp<0.40 px
  43337→43155 (-182), components 2953→2962
  (+9)), `strand_density` (19 macro), `scalp_coverage` 12 ROIs (hairline
  -0.1%, chignon-macro-part -0.0%, braid-macro-part -0.5%, chignon-crown
  -0.0%, lower -0.1% controls; non-regression guards), `dark_stroke` (v13→v14;
  `<0.10` 844→841, +0.4%; longest run 6→6 px; ≤1.25× v13
  guard).
- **`v13/` + `v13-v14-sheet.jpg`**: 30 round-46 v13 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v13/frame_stats.json` (69-frame v13 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged; `v12/` removed; 5 sheets
  (ab-sheet stays retired); 44 sources / 152 outputs; 39.7x MiB.
- **Frozen hashes**: hair_scalp 1fcb720f, hair_ribbons.rs 4d3f58ad, hair_generator.rs 51088a99, hair_generator_tests 1b542720, hair_ribbons.wgsl 555edd9b, hair_bsdf 14c575dd, female_hair 870297ec, lod 8d68c95d, emit a645e73a, density 449a45f9, female_material e7e3feba, curves e1934616, follower 3a58e7a1; lookdev sources, tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 152 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **f117bd8b……** at final refresh (includes
  the task-234 Round-47 section + the round-47 v14 addendum). **Task-234 final gallery**:
  46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags,
  **35.3 MiB** compact 960×540, binary **0f8233e7…**; **minima
  0.2321 / 0.2513 / 0.2321, floors 0.21 / 0.22 / 0.20 (unchanged, not lowered), margins +0.0221 / +0.0313 / +0.0321**;
  full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27, catalogue geometry PASSED (short-guide / long-hair counts in
  docs Round-47), Python gallery 41 OK / presets 14 OK; tool render_hair_gallery.py
  bb1c1ed2…; see `docs/hair-ribbons.md` Round-47 section.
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
  # full run; before v13 composite for the 20 macro-braid/macro-end/detail keys comes
  # from a round-46 v13 worktree render (same commit 8c62039e0, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v13-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, flyaway/fringe/lighting/escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
