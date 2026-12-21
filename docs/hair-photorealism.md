# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 46, task-231/232; look-dev v13): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed; all
presentation work is **image-space post** (it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail). Round 46 (v13) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-231** sources: a new
**real-geometry feathered fringe layer** — fine strands anchored on the front
hairline/temple band, draping forward/down (and slightly outward/side) over the forehead
edge (25–60 mm; radius 0.045–0.11 mm; 4–7 segments; gentle curl/bend + gravity; lighter
pigment/exposure; tapered tip; strict face/eye/nostril/mouth/ear/neck masks; deterministic
static seed; bounded budget) — added to the round-45 task-228 soft area-light key + studio
ambient (shader lighting retained), round-44 task-225 escape strands, round-43 task-222
long wisps, round-42 task-219 60 strips and round-41 task-216 stubble/baby-hair/root-shadow.
Round 46 **adds `fringe_diagnostics`** (2 hairline macros × 3 fixed JPEG ROIs: full
hairline ROI, fringe band, mid-forehead clean band — bright-pink/skin/dark class counts,
mean/p95 luma, edge + 3×3 Laplacian energy; hairline hair-mask coverage/edge/HF;
central-face box on 10 closeup frames) and re-baselines `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` and
`dark_stroke` to v12→v13. **Measured (v12→v13; fringe diagnostics, 2 hairline macros):
hairline-ROI bright-pink 289174→250362 px (**+13.4%**; task-231 target
≥8–15%: met), 54.8717%→47.507% of ROI, dark hair 23.1097%→25.6956%,
mean luma 0.4526→0.427 (-5.7%); hairline edge ×1.190, 3×3
Laplacian ×1.183; per key: chignon +8.3%, high-ponytail +17.9%; fringe-band
dark 23007→33361 px (+5.01 pp) with edge ×1.292;
mid-forehead clean band dark 202→966 px (+0.48 pp) —
reported honestly (it may rise where fringe reaches, or stay flat); hairline hair-mask
coverage 37.2296%→39.3541% (+2.12 pp), hair edge ×1.097, HF
×1.103; central-face box (eyes/nose/mouth/cheeks, 10 closeups) MAD
0.0/255 (max 0.0, px>8 0.0%) — face/eyes untouched.**
**Honest outcome: the hairline-ROI bright-pink drop is MATERIAL (meets the ≥8–15% target). The fringe strands are real geometry but still thin
ribbon strips/sparse wisps, not a full feathered fringe/volume; no wig/cap/solid band is
expected (check contact sheet/macros); #2 hairline stays Partial, #7 lighting stays
Partially improved (task-228 unchanged), #4 shadow still Partial; 0/8, NOT photorealistic.**
**Dark stroke still gone** (v12→v13 primary `<0.10` 844→844 (+0.0%); longest run
6→6 px; v5 pre-fix 8,085 history); parting/crown/lower are
non-regression controls (0.2% / 0.0% / 0.1% / lower 0.2%). Wisp-band proxy
wisp<0.40 px 12949→43337 (+30388), components
661→2953 (+2292). The plan remains to stop calling this
work "photoreal" — historical names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v13 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-45 v12 before-frames in `v12/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v12/frame_stats.json` (v12 hair-mask snapshot); `v12-v13-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.79 MiB**, 44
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

- **v13 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-46 feathered fringe geometry layer (task-231; source-only; no new
  controls/schema/presets; 60 strips/stubble/long wisps/escape/lighting/scalp-shadow
  unchanged)**: a bounded real-geometry fringe of fine forward/down-draping strands
  anchored on the front hairline/temple band over the forehead edge — 25–60 mm; radius
  0.045–0.11 mm; 4–7 segments; gentle curl/bend + gravity; swept forward/down + slight
  outward/part-side; lighter pigment/exposure; tapered tip; layered/overlapping with
  varied length/tilt/curl/root density; deterministic static seed; strict masks (no
  eye/nostril/mouth/ear/neck). Exact counts/ranges/budget and the generator's quick A/B
  are in `docs/hair-ribbons.md` Round-46 section. **Measured here (`fringe_diagnostics`,
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 289174→250362
  px (**+13.4%**; target ≥8–15%: met), 54.8717%→47.507% of ROI, skin
  40.0918%→31.1896%, dark hair 23.1097%→25.6956%, mean luma
  0.4526→0.427; hairline edge ×1.190, 3×3 Laplacian ×1.183; per
  key chignon +8.3%, high-pony +17.9%; fringe-band dark 23007→33361
  px (+5.01 pp), edge ×1.292; mid-forehead clean band dark
  202→966 px (+0.48 pp); hairline hair-mask coverage
  37.2296%→39.3541% (+2.12 pp), hair edge ×1.097, HF
  ×1.103; central-face box MAD 0.0/255 (max 0.0, px>8
  0.0%).** **Honest read: Hairline-ROI bright-pink falls by +13.4% (target ≥8–15%: met); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v12-v13-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v12 (round 45)**: hair-mask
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
  escape. **Measured v10→v12 (round 44)**: escape set 39 frames hair coverage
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
  v12→v13 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 3232→3232 px (**0.0%**),
  1.7584%→1.7584%, mean luma 0.3539→0.3539; **parting**
  chignon-macro-part 18242→18211 (**0.2%**), bright-pink 26.67%→26.62%,
  mean luma 0.4247→0.4246; braid-macro-part 19629→19628 (**0.0%**),
  30.39%→30.38%, mean luma 0.425→0.425; chignon-crown 9405→9397
  (0.1%); **front-hairline/lower-part bands** chignon-lower 8773→8742
  (0.4%), braid-lower 9811→9810 (0.0%), lower totals
  18584→18552 (**0.2%**); **hairline macros** 289174→250362
  (**13.4%**; 54.8717%→47.507%) and dark hair/stubble/wisp
  23.1097%→25.6956%; soft-waves 0.0%, wolf-cut 0.0%, curly 0.0%;
  primary-9 358266→319382 (10.9%); all-12 392997→354113 (9.9%).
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
  6→6 px. **Round-46 v12→v13 non-regression** (v12 = post-task-228 fixed baseline; the
  task-231 change is the feathered fringe geometry layer at the front hairline/temple):
  primary `<0.10` **844→844 (+0.0% vs v12; far below the v5 pre-fix 8,085)**,
  `<0.12` 1829→1827, `<0.20` 7780→7782, mean luma
  0.4283→0.4283; chignon-macro-part 696→696, braid-macro-part
  110→110, chignon-crown 38→38. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (fringe strands at
  the hairline can add dark pixels; guard ≤1.25× v12; no −100% claim).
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
  2,157 scalp triangles / 0.03258 m². Round-42 (task-219) changed the strip count/width (48→60 strips, thinner); round-43 (task-222) added the long-wisp layer; round-44 (task-225) added the escape-strand layer; round-46 (task-231) adds the feathered fringe layer.
- **v12-before and v12-v13 sheet are NOT a post A/B**: post parameters are identical in
  v12 and v13; **both are q91 base / q83 macro** (same JPEG quality settings), so `v12/`
  vs v13 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.2135%, hair edge ratio 0.988, HF ratio 1.001, hair mean abs diff
  3.47/255 (range 2.68–4.63); background mean abs diff 0.49/255,
  background edge/HF ratios 1.766/1.507 avg. **Background caveat**: the v12
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v12 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-46 source changes are the task-231 feathered-fringe geometry layer; post is unchanged from
round 36 (round-42 60-strip/thinner-ribbon/LOD, round-45 soft area-light key/ambient and round-44
escape-strand layers retained).

## 2. Acceptance rubric — current status (round 46, after task-231 feathered-fringe geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; feathered fringe adds visible fine strands at the hairline/temple; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) retained. **NEW round-46 task-231 feathered fringe**: bounded real-geometry forward/down-draping strands on the front hairline/temple (25–60 mm; radius 0.045–0.11 mm; 4–7 segments; curl/bend + gravity; lighter pigment/exposure; tapered tip; strict no-eye/nostril/mouth/ear/neck masks). **Measured v12→v13 (`fringe_diagnostics`, 2 hairline macros)**: hairline ROI bright-pink 289174→250362 px (+13.4%; target ≥8–15%: met), dark hair 23.1097%→25.6956%, edge ×1.190, 3×3 Laplacian ×1.183; hairline hair-mask coverage 37.2296%→39.3541% (+2.12 pp), edge ×1.097, HF ×1.103; fringe-band dark 23007→33361 px (+5.01 pp); central-face box unchanged (MAD 0.0/255). **The fringe strands are real geometry but remain thin ribbon strips / sparse wisps, not a full feathered fringe/volume; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by feathered fringe (hairline pink materially lower); still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v12→v13 844→844 (+0.0%), longest continuous dark run 6→6 px, `<0.20` 7780→7782; no new black band. **Feathered fringe (task-231)**: hairline-ROI bright-pink 289174→250362 px (**+13.4%**; target ≥8–15%: met), 54.8717%→47.507% of ROI, dark hair 23.1097%→25.6956%, mean luma 0.4526→0.427; hairline edge ×1.190, 3×3 Laplacian ×1.183; chignon +8.3%, high-pony +17.9%; fringe-band dark 23007→33361 px, edge ×1.292; **mid-forehead clean band dark 202→966 px (+0.48 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 37.2296%→39.3541% (+2.12 pp), edge ×1.097, HF ×1.103. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.2%, braid-macro-part 0.0%, chignon-crown 0.1%, lower 0.2%. Wisp-band proxy wisp<0.40 px 12949→43337 (+30388), components 661→2953 (+2292); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; escape strands + fringe help a little at hairline/temple; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction, but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. **Round-44 task-225 escape strands** (retained; v10→v11 geometry evidence): escape set 39 frames hair-mask coverage 28.10→28.44%, hair edge/HF 1.005/1.005; back-group coverage 10.95→11.08%, detail 21.53→21.88%; ends/mid/back visible loose strands, front/fringe subtle/occluded. **Round-46 task-231 feathered fringe**: 25–60 mm forward/down strands at the front hairline/temple — hairline-ROI bright-pink +13.4%, hairline edge ×1.190, Laplacian ×1.183, hair-mask coverage 37.2296%→39.3541%; fringe-band dark 23007→33361 px. Still: flyaway/wisp/fringe strands are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain. **Partial; modest, NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate; unchanged by lighting round** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-44/44 wisps/escape are thin tapered strips with a shared tip alpha. **Round-45: the soft area-light key + studio ambient are analytic hair-shading terms only — no shadow maps, no HDRI/GI, no multiple-scattering or strand self-shadow, no soft hair shadow on skin**; shadow/translucency evidence and residuals are unchanged. **Still Partial — not met.** | Real ray-traced/Deep Shadow Maps self-shadowing, multiple scattering / dual-scattering with real transport, translucency from fibre tips, contact shadows on skin/backdrop; reference close-ups with soft shadows. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-41 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained, round-46 re-baseline); DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,476,056 px/frame; 472,917 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 25–1605 px; crown macro 193,817 px; hairline macro foreground face in focus 346–667 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in round 46): measured v11→v12 over 49 frames — hair mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping >0.90 1→1 px; composite mean +0.1%, hi-band edge ×0.945. **Round-46 re-baseline (v12→v13, fringe geometry added)**: lighting set hair mean luma -0.1%, p95 0.4578→0.4561, p99 0.5→0.4989, luma std ×0.985, hi-band edge ×1.050, edge/HF ×1.017/×1.018, >0.90 1.0→1.0 px; composite mean +0.00%, edge ×1.023 — mostly the fringe layer at hairline/forehead, not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); colour saturation 0.3547→0.3546 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 46 adds the task-231 **feathered fringe
geometry layer** (front hairline/temple, forward/down-draping strands, 25–60 mm, lighter
exposure, tapered, strict face/eye masks) and `fringe_diagnostics` (2 hairline macros × 3
fixed JPEG ROIs: hairline ROI, fringe band, mid-forehead clean band). **Hairline-ROI
bright-pink 289174→250362 px (+13.4%; target ≥8–15%: met),
54.8717%→47.507% of ROI; dark hair 23.1097%→25.6956%; mean luma
0.4526→0.427; hairline edge ×1.190, 3×3 Laplacian ×1.183; chignon
+8.3%, high-pony +17.9%; fringe-band dark 23007→33361 px
(+5.01 pp), edge ×1.292; mid-forehead clean band dark 202→966
px (+0.48 pp); hairline hair-mask coverage 37.2296%→39.3541% (+2.12 pp),
edge ×1.097, HF ×1.103; central-face box MAD 0.0/255 (max
0.0, px>8 0.0%).** **Honest read: Hairline-ROI bright-pink falls by +13.4% (target ≥8–15%: met); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe strands are
real geometry but still thin ribbon strips / sparse wisps — not a full feathered
fringe/volume; watch for sparse-stick/wig/cap reading in the macros/sheet; lower front
hairline still pinkish; hairline silhouette still fairly circular.** **Dark zigzag remains
gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v12→v13 primary `<0.10`
844→844 (+0.0%; far below the v5 pre-fix 8,085), longest continuous dark run
6→6 px (no new black band), `<0.20` 7780→7782;
chignon-macro-part 696→696, braid-macro-part 110→110, chignon-crown
38→38. **Controls / non-regression**: parting chignon 26.67%→26.62%
(0.2%), braid 30.39%→30.38% (0.0%), chignon-crown 0.1%, lower
0.2%, all-12 9.9%; wisp-band proxy wisp<0.40 px 12949→43337
(+30388), components 661→2953 (+2292) — clean
forehead may rise; reported honestly. **Escape/strand (round-44 geometry, retained;
v12→v13 re-baseline)**: escape set hair coverage 28.4442%→28.6277% (+0.6%),
hair mean luma +0.0%, edge/HF 1.006/1.006, composite edge/HF
1.015/1.015; **still sparse thin ribbon strips, front/fringe
subtle/occluded before round 46, braid a bundled rope; strand detail Partial; NOT fixed.**
**Flyaways** remain subtle (MAD 0.93/255, 1.49% px >8); **tips** recede visible ends
(−8.7%/−5.8%; ~7% frame height); **head/skin/eyes** not met (generated eyes active;
pore/microheight/roughness atlas active; mannequin skin/scalp/temple exposed; scalp shadow
is a colour blend, not follicles); **shadow/translucency** approximate and unchanged;
colour partial; composition/lighting partial; **reference match not met** (8 boards,
uncalibrated, no perceptual score). The verdict is unchanged: **stylised look-dev on a
synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 46. Each board has the
v13 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v13: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v13: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v13: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v13: bright-pink 26.67%→26.62%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v13 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v13 A/B (`ab_flat`), v12→v13 source-change (`v12_vs_v13`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Fringe / hairline diagnostics (`fringe_diagnostics`, new round 46; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v12/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v12 snapshot → v13
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  289174→250362 px (**+13.4%**; target ≥8–15%: met),
  54.8717%→47.507% of ROI, dark hair 23.1097%→25.6956%, mean luma
  0.4526→0.427 (-5.7%); hairline edge ×1.190, 3×3 Laplacian
  ×1.183; chignon +8.3%, high-pony +17.9%; fringe band dark
  23007→33361 px (+5.01 pp), edge ×1.292; mid-forehead
  clean band dark 202→966 px (+0.48 pp); hairline hair-mask
  coverage 37.2296%→39.3541% (+2.12 pp), edge ×1.097, HF
  ×1.103; central-face box MAD 0.0/255 (max 0.0, px>8
  0.0%).**

  **ROI table**:

  | ROI | group | bright-pink px v12→v13 | bright-pink % v12→v13 | skin % | dark hair % v12→v13 | mean luma v12→v13 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 74202→68044 (-6158) | 78.2722→71.7764 (-6.50 pp) | 64.366→52.5696 | 8.866→9.789 (+0.92 pp) | 0.5401→0.5121 (-5.2%) | 1.425 | 1.421 |
| chignon-hairline | hairline | 134530→123350 (-11180) | 56.5252→51.8277 (-4.70 pp) | 42.7168→35.1563 | 22.4626→22.4773 (+0.01 pp) | 0.4613→0.4425 (-4.1%) | 1.214 | 1.208 |
| chignon-mid-forehead | mid-forehead | 66198→65574 (-624) | 99.3964→98.4595 (-0.94 pp) | 99.1201→92.53 | 0.0946→0.1081 (+0.01 pp) | 0.6489→0.6344 (-2.2%) | 7.762 | 7.990 |
| high-ponytail-fringe-band | fringe-band | 79516→61232 (-18284) | 70.9964→54.6714 (-16.32 pp) | 48.3375→32.0455 | 13.0375→21.5009 (+8.46 pp) | 0.4957→0.4398 (-11.3%) | 1.222 | 1.220 |
| high-ponytail-hairline | hairline | 154644→127012 (-27632) | 53.51→43.9488 (-9.56 pp) | 37.9301→27.9228 | 23.6426→28.346 (+4.70 pp) | 0.4439→0.4114 (-7.3%) | 1.173 | 1.166 |
| high-ponytail-mid-forehead | mid-forehead | 90852→86342 (-4510) | 99.6184→94.6732 (-4.95 pp) | 98.42→85.0811 | 0.1524→0.9803 (+0.83 pp) | 0.6391→0.6108 (-4.4%) | 5.763 | 5.902 |

  **Group totals**:

  | group | ROIs | bright-pink px v12→v13 | reduction | bright-pink % v12→v13 | dark hair px v12→v13 | dark % v12→v13 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 289174→250362 (-38812) | +13.4% | 54.8717→47.507 (-7.36 pp) | 121788→135416 (+13628) | 23.1097→25.6956 (+2.59 pp) | 1.190 | 1.183 |
| fringe-band | 2 | 153718→129276 (-24442) | +15.9% | 74.3317→62.5126 (-11.82 pp) | 23007→33361 (+10354) | 11.1252→16.132 (+5.01 pp) | 1.292 | 1.289 |
| mid-forehead | 2 | 157050→151916 (-5134) | +3.3% | 99.5247→96.2712 (-3.25 pp) | 202→966 (+764) | 0.128→0.6122 (+0.48 pp) | 6.333 | 6.494 |

  **Verdict**: v12→v13 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 289174→250362 px (13.4217% red.), 54.8717%→47.507% of ROI (Δ-7.3647 pp), skin 40.0918%→31.1896%, dark hair 23.1097%→25.6956% (Δ2.5859 pp), mean luma 0.4526→0.427 (-5.7%); hairline edge ×1.1901, 3×3 Laplacian ×1.1831; per key: chignon-hairline bright-pink 134530→123350 (+8.3% red.), pct 56.53%→51.83%, dark 22.46%→22.48%, edge ×1.214, Lap ×1.208; high-ponytail-hairline bright-pink 154644→127012 (+17.9% red.), pct 53.51%→43.95%, dark 23.64%→28.35%, edge ×1.173, Lap ×1.166; FRINGE BAND dark 23007→33361 px (+45.0%), mean luma -8.1%, edge ×1.292, Lap ×1.2887; MID-FOREHEAD CLEAN BAND dark 202→966 px (+378.2% — report honestly; may rise if fringe reaches it), edge ×6.3329; hairline hair-mask coverage 37.2296%→39.3541% (2.1246 pp), hair luma -2.7703%, hair edge ×1.0971, HF ×1.1028; central-face box (10 closeup frames): MAD luma 0.000/255 (max 0.000), px>8 0.000% (max 0.000%), mean luma 0.5739→0.5739 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +13.4% (target ≥8–15%: met); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-46
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v12/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-45 v12 worktree render** (commit 31123ffe6, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v13
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v12→v13
  re-baseline totals: hair mean luma 0.2833→0.2829 (-0.1%), p95 0.4578→0.4561, p99 0.5→0.4989,
  std ×0.985, hi-band edge ×1.050, edge/HF ×1.017/×1.018, >0.90
  1.0→1.0 px; composite mean +0.00%, edge ×1.023, HF
  ×1.022 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v12/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-45 metrics), after = v13 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v12/<key>.jpg` for the
  19 keys with kept v12 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-45 v12 worktree render** (same commit 31123ffe6, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.4442%→28.6277% (+0.6% relative,
  +0.18 pp); hair mean luma +0.0%; hair edge-energy ratio 1.006,
  HF ratio 1.006, 8×8 local-contrast ratio 1.005; composite (39 keys): mean luma
  -0.01%, edge ratio 1.015, HF ratio 1.015.**
  **By group**:

  | group | frames | hair coverage % v12→v13 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.0326→41.3799 (+0.8%) | -0.0 | 1.013 | 1.013 | 1.012 | -0.02% | 1.029 | 1.029 |
| back | 10 | 11.0816→11.0904 (+0.1%) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00% | 1.001 | 1.001 |
| detail | 10 | 21.8888→21.9359 (+0.2%) | +0.1 | 0.998 | 0.998 | 0.996 | +0.01% | 1.001 | 1.001 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v12→v13 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.3493→16.5462 (+0.20 pp) | +0.5 | 0.996 | 0.996 | 0.989 | +0.00% | 1.003 | 1.004 |
| braid-macro-end | macro | 8.8745→8.8745 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-braid | macro | 48.532→48.5415 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.001 | 1.000 |
| soft-waves-macro-end | macro | 34.7727→34.7727 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-macro-braid | macro | 43.4252→43.4252 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-braid | macro | 36.1742→36.2284 (+0.05 pp) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00% | 1.001 | 1.001 |
| chignon-macro-end | macro | 52.3582→52.4038 (+0.05 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| wolf-cut-macro-braid | macro | 38.7487→38.7595 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.001 | 1.000 |
| soft-waves-back | back | 8.2699→8.27 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-detail | detail | 21.8042→21.8067 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-back | back | 30.8492→30.8538 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-detail | detail | 40.5322→40.6568 (+0.12 pp) | +0.0 | 0.999 | 1.000 | 0.998 | +0.00% | 1.002 | 1.002 |
| high-ponytail-back | back | 3.8059→3.8286 (+0.02 pp) | +0.1 | 0.999 | 0.999 | 0.995 | +0.00% | 1.006 | 1.007 |
| high-ponytail-detail | detail | 7.5552→7.6493 (+0.09 pp) | +0.4 | 0.995 | 0.994 | 0.988 | +0.05% | 1.003 | 1.000 |
| sleek-long-back | back | 10.4211→10.4263 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.05% | 1.000 | 1.000 |
| curly-back | back | 17.2961→17.2961 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |

  **Verdict**: v12→v13 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.44%→28.63% (+0.6% relative, +0.18 pp); hair-mask mean luma +0.0%, edge-energy ratio 1.006, HF ratio 1.006, 8x8 local-contrast ratio 1.005; composite (39 keys with before/after): mean luma -0.0%, edge ratio 1.015, HF ratio 1.015; by group: back (n=10) coverage 11.08%→11.09% (+0.1%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.89%→21.94% (+0.2%), edge ratio 0.998, HF ratio 0.998; macro (n=19) coverage 41.03%→41.38% (+0.8%), edge ratio 1.013, HF ratio 1.013. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v12→v13 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v12 `v12/`, after = decoded v13 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  12949→43337 (+30388), coverage 3.7879%→12.6772%
  (+8.89 pp), components 661→2953 (+2292), dark<0.28
  1.7086%→3.0657%, bright-pink 96.1144%→86.7462%, mean
  luma 0.6062→0.5711.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v12→v13 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 12949→43337 (30388), wisp coverage 3.7879%→12.6772% (8.8893 pp), components 661→2953 (2292), longest horizontal wisp run 57→52 px, dark<0.28 1.7086%→3.0657% (1.3571 pp), bright-pink 96.1144%→86.7462% (-9.3682 pp), mean luma 0.6062→0.5711 (-0.0351); hairline macros: bright-pink mean 55.0%→47.9% (-7.1 pp), dark hair/stubble/wisp 23.1%→25.4% (+2.4 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 8310→10104 (+1794) | 15.1091→18.3709 (+3.26 pp) | 297→408 (+111) | 57→52 | 7.1164→7.8727 | 84.6109→81.4745 | 0.5681→0.5508 |
| chignon-hairline-forehead | forehead | 87400 | 196→2238 (+2042) | 0.2243→2.5606 (+2.34 pp) | 7→318 (+311) | 17→17 | 0.0195→0.0858 | 99.7746→97.4199 | 0.6461→0.6255 |
| chignon-hairline-temple-right | temple | 25600 | 246→9135 (+8889) | 0.9609→35.6836 (+34.72 pp) | 45→640 (+595) | 4→13 | 0.0469→2.0664 | 99.0273→63.9922 | 0.5254→0.4318 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3607→12432 (+8825) | 4.8743→16.8 (+11.93 pp) | 304→762 (+458) | 16→26 | 2.4324→5.8257 | 94.8919→82.4973 | 0.6033→0.5557 |
| high-ponytail-hairline-forehead | forehead | 86100 | 577→4209 (+3632) | 0.6702→4.8885 (+4.22 pp) | 6→446 (+440) | 37→37 | 0.1138→0.5796 | 99.3264→94.6225 | 0.6319→0.6072 |
| high-ponytail-hairline-temple-right | temple | 13750 | 13→5219 (+5206) | 0.0945→37.9564 (+37.86 pp) | 2→379 (+377) | 1→11 | 0.0→5.3527 | 99.9055→55.8982 | 0.5092→0.4224 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 12949→43337 (+30388), coverage 3.7879%→12.6772% (+8.89 pp), components 661→2953 (+2292), dark<0.28 1.7086%→3.0657%, bright-pink 96.1144%→86.7462%, mean luma 0.6062→0.5711; Forehead bands (2 ROIs): wisp px 773→6447 (+5674), coverage 0.4455%→3.7159% (+3.27 pp), components 13→764 (+751), dark<0.28 0.0663%→0.3308%, bright-pink 99.5522%→96.0317%, mean luma 0.6391→0.6164; Temple bands (2 ROIs): wisp px 259→14354 (+14095), coverage 0.6582%→36.4778% (+35.82 pp), components 47→1019 (+972), dark<0.28 0.0305%→3.2147%, bright-pink 99.3342%→61.1639%, mean luma 0.5197→0.4285; Hairline-crossing bands (2 ROIs): wisp px 11917→22536 (+10619), coverage 9.238%→17.4698% (+8.23 pp), components 601→1170 (+569), dark<0.28 4.4295%→6.6984%, bright-pink 90.5085%→82.0612%, mean luma 0.5883→0.5536
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v12→v13 | dark hair/stubble/wisp % v12→v13 | mean luma v12→v13 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.39→30.38 | 12.2→12.2 | 0.425→0.425 |
| bubble-ponytail-macro-crown | crown | 2.78→2.78 | 49.19→49.19 | 0.3181→0.3181 |
| chignon-crown | crown-parting-view | 32.88→32.86 | 11.2→11.21 | 0.4445→0.4444 |
| chignon-macro-hairline | hairline | 56.53→51.83 | 22.46→22.48 | 0.4613→0.4425 |
| chignon-macro-part | parting | 26.67→26.62 | 17.56→17.57 | 0.4247→0.4246 |
| high-ponytail-macro-hairline | hairline | 53.51→43.95 | 23.64→28.35 | 0.4439→0.4114 |
| sleek-long-macro-crown | crown | 0.78→0.78 | 21.16→21.16 | 0.3896→0.3896 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v12→v13)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v12/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v13 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v12/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v12 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.0326%→41.3799% (+0.8% relative, +0.35 pp);
  hair mean luma -0.0%; hair edge-energy ratio 1.013; HF ratio
  1.013; 8×8 local-contrast ratio 1.012; composite (9
  keys): luma -0.05%, edge ratio 1.061, HF ratio
  1.061.** Per-view coverage: macro-braid 36.6459→36.7001%,
  macro-end 38.4206→38.4297%, macro-part 57.7662→57.9151%,
  macro-crown 20.4982→21.1423%, macro-hairline 37.2296→39.3541%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v12→v13 non-regression)**: before = decoded round-45 v12 JPEG in `v12/`, after = decoded
  round-46 v13 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v12 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v12→v13 | bright-pink % v12→v13 | mean luma v12→v13 | dark hair/stubble/wisp % v12→v13 | cover % v12→v13 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 728→728 | 0.78→0.78 | 0.3896→0.3896 | 21.16→21.16 | 99.22→99.22 | +0.0% |
| bubble-ponytail-macro-crown | yes | 90200 | 2504→2504 | 2.78→2.78 | 0.3181→0.3181 | 49.19→49.19 | 97.22→97.22 | +0.0% |
| chignon-macro-part | yes | 68400 | 18242→18211 | 26.67→26.62 | 0.4247→0.4246 | 17.56→17.57 | 73.33→73.38 | +0.2% |
| braid-macro-part | yes | 64600 | 19629→19628 | 30.39→30.38 | 0.425→0.425 | 12.2→12.2 | 69.61→69.62 | +0.0% |
| chignon-crown | yes | 28600 | 9405→9397 | 32.88→32.86 | 0.4445→0.4444 | 11.2→11.21 | 67.12→67.14 | +0.1% |
| soft-waves-macro-part | no | 78376 | 7454→7454 | 9.51→9.51 | 0.294→0.294 | 54.04→54.04 | 90.49→90.49 | +0.0% |
| wolf-cut-macro-part | no | 78376 | 17679→17679 | 22.56→22.56 | 0.3411→0.3411 | 27.68→27.68 | 77.44→77.44 | +0.0% |
| curly-macro-part | no | 78376 | 9598→9598 | 12.25→12.25 | 0.3256→0.3256 | 48.03→48.03 | 87.75→87.75 | +0.0% |
| chignon-macro-hairline | yes | 238000 | 134530→123350 | 56.53→51.83 | 0.4613→0.4425 | 22.46→22.48 | 43.47→48.17 | +8.3% |
| high-ponytail-macro-hairline | yes | 289000 | 154644→127012 | 53.51→43.95 | 0.4439→0.4114 | 23.64→28.35 | 46.49→56.05 | +17.9% |
| chignon-macro-part-lower | yes | 28800 | 8773→8742 | 30.46→30.35 | 0.4144→0.4142 | 19.25→19.27 | 69.53999999999999→69.65 | +0.4% |
| braid-macro-part-lower | yes | 26600 | 9811→9810 | 36.88→36.88 | 0.4307→0.4307 | 11.3→11.3 | 63.12→63.12 | +0.0% |

  **Crown-macro totals (2 keys)**: bright-pink 3232→3232 (0.0%
  lower); bright-pink 1.7584%→1.7584%; broad bright-skin
  8.2971%→8.2971% (0.0%); mean luma 0.3539→0.3539;
  dark hair/stubble/wisp 34.9168%→34.9168%; cover 98.2416%→98.2416%.
  **Hairline macros (2 keys)**: bright-pink 289174→250362 (**13.4%**;
  54.8717%→47.507%); broad bright-skin 22.2% lower; mean luma
  0.4526→0.427; dark hair/stubble/wisp 23.1097%→25.6956%; cover
  45.1283%→52.493%. **Front-hairline/lower-part bands (2 keys)**:
  18584→18552 (**0.2%**); 33.5451%→33.4874%; mean luma
  0.4226→0.4225; chignon-lower 8773→8742 (0.4%), braid-lower
  9811→9810 (0.0%). **Primary 9 keys**: 358266→319382 (10.9%),
  mean luma 0.4169→0.4112. **All 12 ROIs**: 392997→354113 (9.9%).
  Per-key: chignon-macro-part 18242→18211 (0.2%; 26.67%→26.62%, mean
  luma 0.4247→0.4246), braid-macro-part 19629→19628 (0.0%;
  30.39%→30.38%, mean luma 0.425→0.425), chignon-crown 9405→9397
  (0.1%); soft-waves 0.0%, wolf-cut 0.0%, curly 0.0%.
  **Verdict**: crown-macro bright-pink px 3232->3232 (+0.0% vs v12); hairline-macro bright-pink 289174->250362 (+13.4% vs v12; MATERIAL drop from the feathered fringe layer (task-231 target >=8-15%); bright-pink 54.9%->47.5% of ROI, mean luma 0.4526->0.4270, dark hair/stubble 23.1%->25.7%); front-hairline/lower-part: chignon-lower 30.5%->30.4% (+0.4%), braid-lower 36.9%->36.9% (+0.0%); parting/crown-view: chignon-macro-part 26.7%->26.6% (+0.2%), braid-macro-part 30.4%->30.4% (+0.0%), chignon-crown 32.9%->32.9% (+0.1%); all 12 ROIs 392997->354113 (+9.9%). FEATHERED FRINGE NOTE: round-46 task-231 adds a real-geometry feathered fringe layer (forward/down-draping front-hairline/temple strands, 25-60 mm, lighter exposure, tapered, strict face/eye/nostril/mouth/ear/neck masks; follows guide/scalp; 60 strips/stubble/wisps/escape/lighting retained). The hairline macro ROIs are the TARGET: bright-pink/skin/dark class counts, mean luma and dark hair/stubble coverage are reported; the fringe strands lower bright-pink materially when they cover forehead pixels (see hairline reduction / per-key values). Parting/crown/lower ROIs are non-regression controls mostly outside the fringe band (small class shifts possible at temple); skin shader/lighting unchanged. Class-count evidence only, not a perceptual score.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v12→v13 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v12 JPEG in `v12/`, after = decoded v13 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v12→v13 | `<0.12` v12→v13 | `<0.20` v12→v13 | mean luma v12→v13 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 696→696 | 1371→1371 | 4745→4747 | 0.4247→0.4246 | 6→6 |
| braid-macro-part | yes | 110→110 | 301→301 | 2074→2074 | 0.425→0.425 | 2→2 |
| chignon-crown | yes | 38→38 | 157→155 | 961→961 | 0.4445→0.4444 | 4→4 |
| soft-waves-macro-part | no | 30→30 | 132→132 | 11369→11369 | 0.294→0.294 | 1→1 |
| wolf-cut-macro-part | no | 25→25 | 62→62 | 1516→1516 | 0.3411→0.3411 | 2→2 |
| curly-macro-part | no | 116→116 | 435→435 | 15037→15038 | 0.3256→0.3256 | 2→2 |

  **Primary totals**: `<0.10` 844→844 (+0.0% vs v12; the v12 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1829→1827, `<0.20`
  7780→7782, mean luma 0.4283→0.4283. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-231 feathered fringe geometry layer change: v12->v13 primary-ROI dark<0.10 px 844->844 (+0.0% vs v12; v12 is already the post-task-228 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7780->7782; mean luma 0.4283->0.4283
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v12 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v12→v13 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v13 studio** over the 69 frames: mean luma 0.185–0.429
  (aggregate 0.281); edge energy 0.0282–0.0685 (aggregate 0.0444);
  high-frequency energy 0.0220–0.0476 (aggregate 0.0309); 8×8 local contrast
  0.0342–0.0721 (aggregate 0.0489). Macro+crown+hairline subset (19 frames):
  mean luma 0.2669; edge 0.0474; HF 0.0325; hair pixels mean 858,053.
  Crown macro (2): mean luma 0.2964; edge 0.0616; hair px mean 438,406.
- **A/B flat→v13** over the 20 flat pairs: mean hair-mask luma shift -0.15%
  (aggregate); edge-energy ratio 1.072; HF ratio 1.068. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v12→v13** (round-45 v12 JPEG evidence, task-228 sources q91/q83 vs round-46 v13,
  task-231 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.2135% avg, hair edge ratio
  0.988, HF ratio 1.001, hair mean abs diff 3.47/255 (range 2.68–4.63);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.766/1.507 avg (background edge ratio inflated because the v12 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v13**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,476,056 pixels/frame blurred; 472,917 far/near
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
  5,205,522); mean added 0.82/255, maximum added 42.5/255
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

## 6. Round-46 changes, feathered-fringe evidence, diagnostics, and reproduce

- **Feathered fringe geometry layer (task-231, source-only; no new controls/schema/presets;
  60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**: a bounded
  real-geometry fringe of fine forward/down-draping strands anchored on the front
  hairline/temple band over the forehead edge — 25–60 mm; radius 0.045–0.11 mm; 4–7
  segments; gentle curl/bend + gravity; swept forward/down + slight outward/part-side;
  lighter pigment/exposure; tapered tip; layered/overlapping with varied length/tilt/curl/
  root density; deterministic static seed; strict face/eye/nostril/mouth/ear/neck masks.
  Exact counts/ranges/budget and the generator's quick A/B are in `docs/hair-ribbons.md`
  Round-46 section. **Measured v12→v13 here (`fringe_diagnostics`, 2 hairline macros × 3
  fixed JPEG ROIs): hairline-ROI bright-pink 289174→250362 px (**+13.4%**;
  target ≥8–15%: met), 54.8717%→47.507% of ROI, dark hair
  23.1097%→25.6956%, mean luma 0.4526→0.427; hairline edge
  ×1.190, 3×3 Laplacian ×1.183; chignon +8.3%, high-pony +17.9%;
  fringe-band dark 23007→33361 px (+5.01 pp); mid-forehead clean
  band dark 202→966 px (+0.48 pp); hairline hair-mask
  coverage 37.2296%→39.3541% (+2.12 pp), edge ×1.097, HF
  ×1.103.** **Honest read: Hairline-ROI bright-pink falls by +13.4% (target ≥8–15%: met); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. Bounded ribbon strips / sparse wisps, not
  a full feathered fringe/volume; #2 hairline stays Partial; 0/8.**
- **New `fringe_diagnostics`**: 2 hairline macros × 3 fixed JPEG ROIs = 6 (hairline ROI;
  fringe band: chignon 470,860–1260,980, high-ponytail 480,780–1280,920; mid-forehead clean
  band: chignon 500,980–1240,1070, high-ponytail 500,920–1260,1040) — bright-pink / skin /
  dark class counts & pct, mean/p95 luma, edge energy, 3×3 Laplacian energy; hairline
  hair-mask coverage/luma/edge/HF; central-face box (640,640–1060,900: eyes/nose/mouth/
  cheeks; forehead above may receive fringe strands) MAD on 10 closeup frames. Before =
  decoded v12/ JPEG; after = decoded frames/ JPEG. Independent JPEG recompute guard:
  class counts for all 6 ROIs × both sides via sips→BMP; edge/Laplacian on the 2 hairline
  ROIs; central-face MAD/px>8 on all 10 closeups; hairline ROI equals `scalp_coverage`.
- **Existing diagnostics re-baselined**: `lighting_diagnostics` (49 macro/back/detail/
  closeup: v12→v13 re-baseline; task-228 lighting retained/unchanged; fringe hair local at
  hairline/forehead; other frames near-controls; mean luma -0.1%, hi-band edge
  ×1.050, edge/HF ×1.017/×1.018, >0.90 1.0→1.0 px; composite
  mean +0.00%); `escape_diagnostics` (39; escape geometry round 44 retained;
  before = v12 snapshot + decoded v12/ or round-45 v12 side render); `wisp_diagnostics`
  (6 ROIs: hairline-crossing/temple expected to rise; clean-forehead bands may rise —
  reported honestly; wisp<0.40 px 12949→43337 (+30388),
  components 661→2953 (+2292)); `strand_density` (19
  macro); `scalp_coverage` 12 ROIs (hairline macro TARGET: 13.4%; chignon-macro-part
  0.2%, braid-macro-part 0.0%, chignon-crown 0.1%, lower 0.2% controls;
  guards: hairline reduction ≥2% (target ≥8–15% reported), other primary ≤+5%, secondary
  ≤+12%, mean luma ≤+0.008); `dark_stroke` (v12→v13; `<0.10` 844→844, +0.0%;
  longest run 6→6 px; ≤1.25× v12 guard).
- **`v12/` + `v12-v13-sheet.jpg`**: 30 round-45 v12 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v12/frame_stats.json` (69-frame v12 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged; `v11/` removed; 5 sheets
  (ab-sheet stays retired); 39.79 MiB, 44 sources / 152 outputs.
- **Frozen hashes**: hair_ribbons.wgsl 555edd9b, hair_bsdf 14c575dd, hair_scalp d121e069, hair_ribbons.rs f726168a, hair_generator_tests c2f4770b, female_hair 870297ec, lod 8d68c95d, emit a645e73a, density 449a45f9, female_material e7e3feba, hair_generator 18f30811, curves e1934616, follower 3a58e7a1; lookdev sources, tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 152 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **50dc7e04……** at final refresh (includes
  the task-231 Round-46 section + the round-46 v13 addendum). **Task-231 final gallery**:
  46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags,
  **35.7 MiB** compact 960×540, binary **81834a01…**; **minima
  0.2283 / 0.2572 / 0.2283, floors 0.21 / 0.22 / 0.20 (unchanged, not lowered), margins +0.0183 / +0.0372 / +0.0283**;
  full lib 336 passed / 0 failed / 181 ignored, catalogue geometry PASSED (short-guide 11,650 / long-hair 13,150; range 11,500–13,300), Python gallery 41 OK / presets 14 OK;
  tool render_hair_gallery.py eafa628d…; see `docs/hair-ribbons.md` Round-46 section.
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
  # full run; before v12 composite for the 20 macro-braid/macro-end/detail keys comes
  # from a round-45 v12 worktree render (same commit 31123ffe6, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v12-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, fringe/lighting/escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
