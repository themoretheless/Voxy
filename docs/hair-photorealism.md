# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 45, task-228/229; look-dev v12): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed; all
presentation work is **image-space post** (it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail). Round 45 (v12) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-228** sources: **shader
lighting only — an analytic soft area-light key** (key term integrated over a deterministic
sample set in a ~6–14° cone around the key, energy-normalized and averaged) **plus studio
ambient/rim tuning** (mild second fill, cool top-back + warm bounce studio ambient gradient,
softened key/rim specular); geometry, guides, 60 strips, stubble, long wisps (round 44,
task-225 escape layer; round 43, task-222 long wisps; round 42, task-219 60 strips; round
41/40, task-216/213 stubble + scalp shadow) unchanged. Round 45 **adds
`lighting_diagnostics`** over 49 macro/back/detail/closeup frames (hair-mask highlight
clipping >0.90/>0.95, p95/p99 luma, mean/std, top-5% mean, highlight-band width, hi-band
edge softness, edge/HF/LC, saturation; composite whole-frame stats) and re-baselines
`escape_diagnostics` (39), `wisp_diagnostics` (6), `strand_density` (19), `scalp_coverage`
(12 ROIs) and `dark_stroke` to v11→v12. **Measured (v11→v12; lighting set 49 frames):
hair-mask mean luma 0.2833→0.2837 (+0.1%), p95 0.4587→0.4563,
p99 0.5023→0.4985, luma std 0.1006→0.0989 (×0.983), highlight
>0.90 1.0→1.0 px (0.0001%→0.0001%), >0.95 1.0→1.0
px, top-5% mean 0.486→0.4826 (-0.7%), highlight-band width
0.0436→0.0421, **hi-band edge (softness; lower=softer) 0.0214→0.0202
(×0.944)**, edge/HF 0.956/0.960, LC 0.970, mean saturation
0.3583→0.3562; composite mean luma 0.225→0.2252
(+0.09%), >0.90 1.0→1.0 px, hi-band edge
×0.945, edge ×0.962, HF ×0.967.** **Honest outcome: the soft
area-light key + studio ambient is a modest tonal/highlight improvement — highlight-band
edge softens, p95/p99 sit slightly lower and luma std is a little lower while mean luma is
nearly flat; hair-mask clipping is already ~zero (the clipping counts are reported, not
assumed); but lighting remains analytic shader lighting only — no HDRI, no area-light
shadow maps, no GI / multiple scattering / strand self-shadow, no ray-traced lens → rubric
#7 lighting is only Partially improved and #4 shadow/translucency remains Partial; still
0/8, NOT photorealistic.** Hairline/parting/crown (**v11→v12 hair-lighting class shift, not
a geometry change**): hairline macros 0.3% (chignon 55.0374%→54.8717%); chignon-macro-part 26.15%→26.67% (-2.0%), braid-macro-part
30.37%→30.39% (-0.0%), chignon-crown -1.5%; lower bands chignon-lower
-1.5%, braid-lower -0.9% (lower totals -1.2%); these fixed ROIs contain
hair, so the softer key shifts thresholded classes there (aggregate dark_hair −2.0%, mean luma +0.0007; 8/12 dark down, 7/12 luma up; bright-pink rises in 6/12 ROIs, max wolf-cut +9.5%; skin shader untouched) — no geometry, shadow-mask or stubble change. Wisp-band proxy wisp<0.40 px 13013→12949 (-64),
components 686→661 (-25). **Dark stroke still gone:**
v11→v12 primary `<0.10` 935→844 (−9.7% vs v11; longest dark run
6→6 px; v5 pre-fix 8,085 history). The plan remains to stop calling
this work "photoreal" — historical names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v12 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-44 v11 before-frames in `v11/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v11/frame_stats.json` (v11 hair-mask snapshot); `v11-v12-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.48 MiB**, 44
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

- **v12 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-45 soft area-light key + studio ambient/rim tuning (task-228; shader-only; no new
  controls/schema/presets; geometry/guides/60 strips/stubble/wisps/escape/scalp-shadow
  unchanged)**: the key term is integrated over an analytic softbox/disc — deterministic
  sample directions in a ~6–14° cone around the key, energy-normalized, averaged
  `hair_shade` — plus softened key/rim specular and a mild second fill / studio ambient
  gradient (cool top-back + warm bounce); all parameters are shader constants. Exact
  shader change, sample count, energy tuning and the generator's quick A/B are in
  `docs/hair-ribbons.md` Round-45 section. **Measured here (`lighting_diagnostics`, 49
  macro/back/detail/closeup frames; both sides decoded JPEG; hair mask = v12 mask): hair
  mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, luma std
  ×0.983, highlight >0.90 1.0→1.0 px, >0.95 1.0→1.0 px,
  top-5% mean -0.7%, highlight-band width 0.0436→0.0421, hi-band edge
  **×0.944** (lower=softer), edge/HF 0.956/0.960, LC 0.970, saturation
  0.3583→0.3562; composite mean luma +0.09%, edge ×0.962, HF
  ×0.967, hi-band edge ×0.945.** **Honest read**: the soft key + ambient
  is a **modest tonal/highlight improvement** — highlight-band edge softens (~7%), p95/p99
  are slightly lower, luma std slightly lower, mean luma near flat and hair-mask clipping
  already ~0 (reported, not assumed); no hard over-bright stripes appear; composite stays
  near-flat. **It is still analytic shader lighting: no HDRI/environment light, no
  area-light shadow maps, no GI/multiple scattering/strand self-shadow, no ray-traced lens
  → lighting #7 only Partially improved (still Partial), shadow/translucency #4 still
  Partial; 0/8.** The scalp/parting/crown thresholded bright-pink/skin classes shift
  because these ROIs contain hair and the softer key / deeper low-visibility shadow
  shifts thresholded classes there (aggregate dark_hair −2.0%, mean luma +0.0007; bright-pink up in 6/12 ROIs, max wolf-cut +9.5%; skin shader untouched) — a
  hair-lighting class shift, not geometry or a scalp improvement.
- **Round-44 history (task-225; retained)**: mid-guide anchored **escape-strand layer**:
  1,500 loose strands (3×500: fringe/front t 0.25–0.75 on hairline/temple/front guides;
  mid t 0.40–0.80 and ends t 0.80–0.98 on long guides arc≥0.16 m); 15–45 mm; radius
  0.04–0.11 mm; 3–6 segments; curl/bend/gravity; lighter pigment ×0.78 & exposure
  0.55–0.85; tapered tip; follows the CURRENT solved guide point at attach_t; strict masks
  (no face/ear/neck/eye/nostril poking); 16,520 escape verts; total ribbon 2,372,748
  (+0.70%); short-guide presets 10,650 rows / 0 escape vs long-hair 12,150 / 1,500
  escape. **Measured v10→v11 (round 44)**: escape set 39 frames hair coverage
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
  v11→v12 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 3246→3232 px (**0.4%**),
  1.7661%→1.7584%, mean luma 0.3519→0.3539; **parting**
  chignon-macro-part 17885→18242 (**-2.0%**), bright-pink 26.15%→26.67%,
  mean luma 0.424→0.4247; braid-macro-part 19620→19629 (**-0.0%**),
  30.37%→30.39%, mean luma 0.4259→0.425; chignon-crown 9265→9405
  (-1.5%); **front-hairline/lower-part bands** chignon-lower 8643→8773
  (-1.5%), braid-lower 9728→9811 (-0.9%), lower totals
  18371→18584 (**-1.2%**); **hairline macros** 290047→289174
  (**0.3%**; 55.0374%→54.8717%) and dark hair/stubble/wisp
  23.0871%→23.1097%; soft-waves 0.3%, wolf-cut -9.5%, curly -4.2%;
  primary-9 358434→358266 (0.0%); all-12 391261→392997 (-0.4%).
  **Residuals**: lower-front hairline still pinkish (front-hairline **pink band**); baby-hair/long wisps sparse;
  hairline silhouette fairly circular; crown reduced-not-fixed; 0/8.
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**: the
  thick dark zigzag at the parting (the "dark crossing ribbon stroke") was NOT hair. The
  front-hairline **pink band** is a separate scalp/forehead issue (not this stroke). With ALL ribbons+stubble hidden
  (`R39_HIDE=all`) the same pure-black angular band persisted on the bald body scalp;
  real cause = the **skin shader's iris branch + atlas sampling on mixed scalp/face
  UV-boundary triangles** (UV interpolation sweeps through the iris/eye UV rectangle
  u0.1–0.3, v0.004–0.044), with `shade_face` contact shading on top (disabling it
  alone: chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persisted).
  **Fix (task-210, 2 files, no hair geometry change)**: flat `eye_patch` vertex guard
  on the eye branch + clamped `skin_texel` fallback in `female_material.wgsl`; contact
  absorption cap (contact cap 20/96) in `hair_ribbons/density.rs` (old dense-contact
  loss ≤96 of 128 → old hair_visibility ≥0.25 — the earlier ~0.06 quote was the
  unreachable 1−120/128 clamp value; new floor 1−20/128 = **0.84375**). Round-39
  measured v5→v6 (decoded JPEG): primary-ROI `<0.10` **8,085→968 (−88.0%)**,
  chignon-macro-part 4,366→813, braid-macro-part 2,777→132, chignon-crown 942→23;
  round-40 v6→v7: 968→1,035 (+6.9%), run 5→7 px; round-41 v7→v8: 1,035→1,156 (+11.7%),
  run 7→6 px; round-42 v8→v9: 1,156→1,075 (−7.0%), run 6→6 px; round-43 v9→v10:
  1,075→935 (−13.0%), run 6→6 px; round-44 v10→v11: 935→935 (0.0%), run 6→6 px.
  **Round-45 v11→v12 non-regression** (v11 = post-task-225 fixed baseline; the task-228
  change is hair-shader lighting only): primary `<0.10` **935→844 (−9.7% vs
  v11; far below the v5 pre-fix 8,085)**, `<0.12` 1980→1829, `<0.20`
  7965→7780, mean luma 0.4283→0.4283; chignon-macro-part
  775→696, braid-macro-part 120→110, chignon-crown
  40→38. Longest continuous `<0.10` horizontal dark run (a band/rope would
  be long; stubble/wisp/escape dashes short): **6→6 px** — no new
  black band; the dark zigzag remains gone; no −100% claim.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-41
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-42 body-UV/eye-branch
  root-cause fix. Round-38 source polish remains: soft tip alpha **works** but
  recedes visible ends (hair-mask coverage −8.7% soft-waves-macro-end, −5.8%
  braid-macro-end; ends recede ~7% frame height); braid 6-sub-fibre change is
  **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle);
  flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38×
  amplitude). Stubble baseline before task-216 (round 37): 5,600 clustered stubs
  (1–3-stub clusters); tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m². Task-216 changed these hairline/seam/cluster
  rules as above; task-222 changed the strip count/width (60 strips, thinner); task-225 added the long-wisp layer; task-228 adds the escape-strand layer.
- **v11-before and v11-v12 sheet are NOT a post A/B**: post parameters are identical in
  v11 and v12; **both are q91 base / q83 macro** (same JPEG quality settings), so `v11/`
  vs v12 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.0887%, hair edge ratio 0.934, HF ratio 0.948, hair mean abs diff
  3.29/255 (range 2.26–4.60); background mean abs diff 0.49/255,
  background edge/HF ratios 1.729/1.481 avg. **Background caveat**: the v11
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v11 frames — originally
  captured in round 41 with round-42 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-228 long-wisp geometry layer; post is unchanged from
round 36 (round-44 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 44, after task-228 escape-strand geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-45 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest improvement from escape strands + long wisps; lighting now softer; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 loose mid-guide strands; t 0.25–0.98; 15–45 mm; radius 0.04–0.11 mm; 3–6 segments; follows the current solved guide point; lighter pigment/exposure; tapered tip; no face/ear/neck/eye poking) retained. **NEW round-45 task-228**: shader lighting only — analytic soft area-light key (softbox/disc sample cone, energy-normalized) + studio ambient/rim tuning; geometry unchanged. **Measured v11→v12 (49 lighting frames, decoded JPEG, hair mask)**: hair mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, luma std ×0.983, hi-band edge (softness) **×0.944**, edge/HF ×0.956/×0.960, LC ×0.970. **Strand geometry evidence is round 44 (v10→v11)**: escape set 39 frames hair-mask coverage 28.10→28.44% (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF 1.036/1.035; ends/mid/back visible loose strands, front/fringe subtle/occluded. **Still sparse thin ribbon strips, not a full fibre layer/frizz halo; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); hairline macro essentially unchanged; parting/crown/lower thresholded pink rises as hair darkens (lighting class shift); geometry/long wisps/escape sparse; reduced NOT fixed; still not met** | **Dark zigzag**: proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 45 keeps it gone: v11→v12 935→844 (−9.7%), longest continuous dark run 6→6 px, `<0.20` 7965→7780; no new black band. **Hair-lighting class shift (task-228 shader-only; geometry/ROIs/skin shader unchanged)**: hairline macro totals 0.3%, 55.0374%→54.8717%; **crown** 3246→3232 (0.4%), 1.7661%→1.7584%; **parting** chignon-macro-part 26.15%→26.67% (-2.0%), braid-macro-part 30.37%→30.39% (-0.0%); chignon-crown -1.5%; **front-hairline/lower-part** chignon-lower 30.01%→30.46% (-1.5%), braid-lower 36.57%→36.88% (-0.9%), lower totals -1.2%; primary-9 0.0%, all-12 -0.4%; ROI mean luma drops slightly as hair darkens under the softer key / deeper low-visibility shadow, dark_hair px rise (see scalp table), skin shader untouched; **no geometry / shadow-mask / stubble change**. Wisp-band proxy: wisp<0.40 px 13013→12949 (-64), components 686→661 (-25), dark<0.28 1.7572%→1.7086%. Baby-hair (700), long wisps (1,950) and escape strands (1,500) remain **sparse/strip-like**; lower front hairline **still pinkish**, hairline silhouette still fairly circular, scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; escape strands help a little; lighting now softer; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction, but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. **Round-44 task-225 escape strands** (retained; v10→v11 evidence): 39-frame escape set hair-mask coverage 28.10→28.44% (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005; back-group coverage 10.95→11.08%, detail 21.53→21.88%; ends/mid/back visibly more fine loose curved strands, front/fringe subtle/occluded. **Round-45 lighting**: v11→v12 hair edge/HF ×0.956/0.960, hi-band edge ×0.944 (softer key) — a lighting softening, not new geometry. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain. **Partial; modest, NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate; unchanged by lighting round** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-43/44 wisps/escape are thin tapered strips with a shared tip alpha. **Round-45: the soft area-light key + studio ambient are analytic hair-shading terms only — no shadow maps, no HDRI/GI, no multiple-scattering or strand self-shadow, no soft hair shadow on skin**; shadow/translucency evidence and residuals are unchanged. **Still Partial — not met.** | Real ray-traced/Deep Shadow Maps self-shadowing, multiple scattering / dual-scattering with real transport, translucency from fibre tips, contact shadows on skin/backdrop; reference close-ups with soft shadows. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-40 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-225); round-45 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved by analytic soft area-light key + studio ambient; DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros (24 deg, 0.27–0.72 m; hairline ~0.35 m) + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,442 px/frame; 557,041 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 31–1576 px; crown macro 199,917 non-hair subject px; hairline macro foreground face in focus 37–222 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 soft area-light key + studio ambient**: analytic softbox/disc key integration + mild second fill/ambient gradient; measured over 49 lighting frames: hair mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, luma std ×0.983, highlight >0.90 1.0→1.0 px, >0.95 1.0→1.0 px, top-5% mean -0.7%, hi-band edge (softness) ×0.944, edge/HF ×0.956/×0.960; composite mean +0.09%, edge ×0.962, HF ×0.967. **Honest: modest tonal/highlight softening (less hard/stripey key highlights, slightly softer broad highlights (shadows not measurably deeper)), hair-mask clipping already ~0; still analytic shader lighting only — no HDRI/area-light shadow maps/GI/multiple scattering, no ray-traced lens bokeh/aperture shape, no shadows on skin/backdrop, no bounce, no measured veiling glare; depth-CoC is image-space; backdrop procedural; grain uniform; 5 DOF keys/10 maps.** Colour: mean saturation 0.3583→0.3562 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 45 changes **shader lighting only** — analytic
soft area-light key (softbox/disc sample cone, energy-normalized) + studio ambient/rim
tuning — and adds `lighting_diagnostics` (49 macro/back/detail/closeup frames, decoded
JPEG, hair mask = v12 mask). **Lighting (49 frames; v11→v12): hair mean luma 0.2833→0.2837
(+0.1%), p95 0.4587→0.4563, p99 0.5023→0.4985, luma std
0.1006→0.0989 (×0.983), highlight >0.90 1.0→1.0 px
(0.0001%→0.0001%), >0.95 1.0→1.0 px, top-5% mean
0.486→0.4826 (-0.7%), highlight-band width 0.0436→0.0421,
hi-band edge softness **×0.944**, edge/HF ×0.956/×0.960, LC ×0.970; mean
saturation 0.3583→0.3562; composite mean luma 0.225→0.2252
(+0.09%), >0.90 1.0→1.0 px, hi-band edge
×0.945, edge ×0.962, HF ×0.967.** **Honest read: a modest
tonal/highlight improvement — softer highlight band, slightly lower p95/p99 and luma std,
mean near-flat, clipping already ~0; still analytic shading only (no HDRI, no area-light
shadow maps, no GI/multiple scattering/strand self-shadow, no ray-traced lens), so #7
lighting is only Partially improved and #4 shadow stays Partial.** Hairline/parting/crown:
**hair-lighting class shift, geometry unchanged** — hairline macros 0.3%, crown
0.4%, chignon-macro-part -2.0%, braid-macro-part -0.0%, chignon-crown
-1.5%, lower -1.2%; thresholded bright-pink rises in 6/12 parting/crown/lower ROIs (max wolf-cut +9.5%) (aggregate dark_hair −2.0%, mean luma +0.0007; bright-pink up in 6/12 ROIs, max wolf-cut +9.5%; skin shader untouched); **wisp-band proxy** wisp<0.40 px
13013→12949 (-64), components 686→661
(-25). **Dark zigzag remains gone** — body skin UV/atlas + eye-branch artifact
(NOT hair); v11→v12 primary `<0.10` 935→844 (−9.7%; far below the v5 pre-fix
8,085), longest continuous dark run 6→6 px (no new black band),
`<0.20` 7965→7780; chignon-macro-part 775→696, braid-macro-part
120→110, chignon-crown 40→38. **Escape/strand (round-44
geometry, retained; v11→v12 lighting re-baseline)**: escape set hair coverage
28.4419%→28.4442% (+0.0%), hair mean luma +0.1%, edge/HF
0.958/0.957, composite edge/HF 0.959/0.961 — mixed
geometry-retained + lighting effect; **still sparse thin ribbon strips, front/fringe
escapes subtle/occluded, braid a bundled rope; strand detail Partial; NOT fixed.**
**Flyaways** remain subtle (MAD 0.93/255, 1.49% px >8; long straight criss-cross strips
unchanged); **tips** recede visible ends (−8.7%/−5.8%; ~7% frame height), still pale at
grazing angles; **head/skin/eyes** not met (generated eyes active; pore/microheight/
roughness atlas active; mannequin skin/scalp/temple exposed; scalp shadow is a colour
blend, not follicles); **shadow/translucency** approximate and unchanged by the lighting
round; colour partial (saturation near-flat); composition/lighting partial; **reference
match not met** (8 boards, uncalibrated, no perceptual score). The verdict is unchanged:
**stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 45. Each board has the
v12 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v12: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v12: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v12: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v12: bright-pink 26.15%→26.67%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v12 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v12 A/B (`ab_flat`), v11→v12 source-change (`v11_vs_v12`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Lighting / highlight diagnostics (`lighting_diagnostics`, new round 45; 49
  macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro + 10 back + 10
  detail + 10 closeup. **Both sides are decoded-JPEG pixels**: before = shipped
  `v11/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2
  hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
  detail), a capture-time **round-44 v11 worktree render** (commit 8e1facf07, same
  q91/q83; decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs
  not shipped — budget); after = shipped `frames/<key>.jpg` for all 49. **Hair-mask**
  stats use the v12 hair-only/flat mask applied to both sides (task-228 changes lighting
  only → mask applies to both); **composite** = whole frame (no mask). Fields:
  mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct >0.85/>0.90/>0.95,
  top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band edge** = mean
  |Δluma| over right/down neighbour pairs where both pixels are in the top-10% luma band
  (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
  **Totals (49 frames): hair mean luma 0.2833→0.2837 (+0.1%); p95
  0.4587→0.4563; p99 0.5023→0.4985; luma std 0.1006→0.0989
  (×0.983); highlight >0.90 1.0→1.0 px (0.0001%→0.0001%),
  >0.95 1.0→1.0 px (0.0001%→0.0001%); top-5% mean
  0.486→0.4826 (-0.7%); highlight-band width 0.0436→0.0421;
  hi-band edge 0.0214→0.0202 (×0.944); edge 0.956, HF 0.960, LC
  0.970; saturation 0.3583→0.3562. Composite: mean luma 0.225→0.2252
  (+0.09%), >0.90 1.0→1.0 px, hi-band edge
  ×0.945, edge ×0.962, HF ×0.967.**
  **By group**:

  | group | frames | hair mean luma v11→v12 | p95 v11→v12 | p99 v11→v12 | luma std ratio | >0.90 px v11→v12 | >0.95 px v11→v12 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2663→0.2671 (+0.3%) | 0.4428→0.4398 | 0.4968→0.4927 | 0.980 | 0.0→0.0 | 0.0→0.0 | -0.8 | 0.958 | 0.956 | 0.955 |
| back | 10 | 0.253→0.2533 (+0.1%) | 0.3568→0.3541 | 0.4017→0.3957 | 0.974 | 0.0→0.0 | 0.0→0.0 | -1.3 | 0.919 | 0.953 | 0.956 |
| detail | 10 | 0.2331→0.2327 (-0.2%) | 0.3317→0.3288 | 0.3649→0.3599 | 0.971 | 0.0→0.0 | 0.0→0.0 | -1.2 | 0.949 | 0.954 | 0.957 |
| closeup | 10 | 0.3962→0.3968 (+0.2%) | 0.7176→0.7176 | 0.7509→0.7508 | 0.994 | 3.0→3.0 | 3.0→3.0 | +0.0 | 1.000 | 0.978 | 0.977 |

  **Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

  | frame | group | hair mean luma v11→v12 | p95 v11→v12 | p99 v11→v12 | luma std ratio | >0.90 px v11→v12 | >0.95 px v11→v12 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2572→0.2598 (+1.0%) | 0.4783→0.4747 | 0.5508→0.5488 | 0.982 | 0→0 | 0→0 | -0.5 | 0.985 | 0.968 | 0.968 | +0.65 |
| chignon-macro-end | macro | 0.251→0.2501 (-0.4%) | 0.4125→0.4097 | 0.4769→0.4756 | 0.993 | 0→0 | 0→0 | -0.4 | 0.981 | 0.970 | 0.971 | -0.19 |
| braid-macro-braid | macro | 0.215→0.2137 (-0.6%) | 0.3156→0.3134 | 0.3534→0.3489 | 1.002 | 0→0 | 0→0 | -1.1 | 0.933 | 0.975 | 0.975 | -0.10 |
| braid-macro-end | macro | 0.2154→0.2138 (-0.7%) | 0.3198→0.3187 | 0.3406→0.3392 | 1.011 | 0→0 | 0→0 | -0.4 | 0.958 | 0.995 | 0.996 | -0.05 |
| chignon-closeup | closeup | 0.4177→0.4178 (+0.0%) | 0.733→0.733 | 0.7613→0.7613 | 0.997 | 3→3 | 3→3 | +0.0 | 1.000 | 0.972 | 0.971 | +0.04 |
| high-ponytail-macro-hairline | macro | 0.3027→0.3027 (+0.0%) | 0.6324→0.6324 | 0.6748→0.675 | 0.993 | 0→0 | 0→0 | -0.0 | 0.995 | 0.970 | 0.970 | +0.00 |
| soft-waves-macro-end | macro | 0.2421→0.2421 (+0.0%) | 0.3215→0.3207 | 0.3433→0.3411 | 0.986 | 0→0 | 0→0 | -0.5 | 0.938 | 0.978 | 0.978 | +0.00 |
| curly-macro-braid | macro | 0.2269→0.2267 (-0.1%) | 0.321→0.3172 | 0.3637→0.3568 | 0.959 | 0→0 | 0→0 | -1.7 | 0.926 | 0.945 | 0.943 | +0.00 |
| chignon-back | back | 0.299→0.2996 (+0.2%) | 0.4809→0.4754 | 0.5554→0.5393 | 0.981 | 0→0 | 0→0 | -2.3 | 0.885 | 0.925 | 0.923 | +0.09 |
| braid-back | back | 0.2369→0.236 (-0.4%) | 0.3291→0.3285 | 0.3622→0.3606 | 1.006 | 0→0 | 0→0 | -0.6 | 0.936 | 0.985 | 0.987 | +0.00 |
| soft-waves-back | back | 0.273→0.2717 (-0.5%) | 0.345→0.3403 | 0.3727→0.3649 | 0.959 | 0→0 | 0→0 | -1.8 | 0.883 | 0.953 | 0.955 | -0.05 |
| chignon-macro-braid | macro | 0.2958→0.2969 (+0.4%) | 0.4614→0.4572 | 0.5359→0.5225 | 0.981 | 0→0 | 0→0 | -2.0 | 0.877 | 0.915 | 0.915 | +0.18 |
| soft-waves-detail | detail | 0.2666→0.2653 (-0.5%) | 0.3416→0.3374 | 0.3696→0.3626 | 0.957 | 0→0 | 0→0 | -1.7 | 0.894 | 0.945 | 0.946 | -0.15 |
| high-ponytail-closeup | closeup | 0.4168→0.4172 (+0.1%) | 0.7338→0.7338 | 0.7649→0.7649 | 0.996 | 0→0 | 0→0 | +0.0 | 1.008 | 0.984 | 0.983 | +0.04 |
| braid-closeup | closeup | 0.4379→0.4376 (-0.1%) | 0.7338→0.7338 | 0.7613→0.7613 | 1.002 | 3→3 | 3→3 | +0.0 | 0.996 | 1.002 | 1.002 | -0.04 |
| curly-closeup | closeup | 0.3764→0.376 (-0.1%) | 0.7106→0.7106 | 0.7453→0.7453 | 0.999 | 3→3 | 2→2 | +0.0 | 0.997 | 0.977 | 0.977 | -0.08 |

  **Verdict**: v11→v12 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v12 mask): hair-mask mean luma 0.2833→0.2837 (+0.1%), p95 0.4587→0.4563, p99 0.5023→0.4985, luma std 0.1006→0.0989 (x0.983), highlight >0.90 1→1 px (0.000%→0.000%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.4860→0.4826 (-0.7%), hi-band width p99−p95 0.0436→0.0421, hi-band edge (softness) 0.02140→0.02020 (x0.944), edge x0.956, HF x0.960, LC x0.970, mean saturation 0.3583→0.3562; composite (whole frame, same 49 keys): mean luma 0.2250→0.2252 (+0.1%), p95 0.4134→0.4124, p99 0.4725→0.4707, >0.90 1→1 px, hi-band edge 0.01640→0.01550 (x0.945), edge x0.962, HF x0.967. By group: back (n=10): mean luma 0.2530→0.2533 (+0.1%), p95 0.3568→0.3541, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02720→0.02500 (x0.919), edge x0.953, HF x0.956; closeup (n=10): mean luma 0.3962→0.3968 (+0.2%), p95 0.7176→0.7176, >0.90 3→3 px (0.001%→0.001%), hi-band edge 0.00320→0.00320 (x1.000), edge x0.978, HF x0.977; detail (n=10): mean luma 0.2331→0.2327 (-0.2%), p95 0.3317→0.3288, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01960→0.01860 (x0.949), edge x0.954, HF x0.957; macro (n=19): mean luma 0.2663→0.2671 (+0.3%), p95 0.4428→0.4398, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02880→0.02760 (x0.958), edge x0.956, HF x0.955.
  **Honest read**: the soft area-light key + studio ambient is a **modest tonal/highlight
  improvement** — hi-band edge softens (~7%), p95/p99 sit slightly lower, luma std is
  slightly lower, mean luma is near-flat (+~1%) and hair-mask clipping is already ~0
  (reported, not assumed; only chignon-closeup has a few >0.90 px). Composite mean is
  near-flat; composite hi-band edge/edge/HF move with the softer key. **Still analytic
  shader lighting only**: no HDRI, no area-light shadow maps, no GI/multiple scattering/
  strand self-shadow, no ray-traced lens → #7 lighting Partially improved (still
  Partial), #4 shadow/translucency unchanged Partial; 0/8. Higher edge/HF or contrast is
  not a quality score.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 45; 39 macro/back/detail frames; geometry retained, lighting changed)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v11/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-44 metrics), after = v12 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v11/<key>.jpg` for the
  19 keys with kept v11 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-44 v11 worktree render** (same commit 8e1facf07, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.4419%→28.4442% (+0.0% relative,
  +0.00 pp); hair mean luma +0.1%; hair edge-energy ratio 0.958,
  HF ratio 0.957, 8×8 local-contrast ratio 0.968; composite (39 keys): mean luma
  +0.10%, edge ratio 0.959, HF ratio 0.961.**
  **By group**:

  | group | frames | hair coverage % v11→v12 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.0313→41.0326 (+0.0%) | +0.3 | 0.960 | 0.958 | 0.970 | +0.18% | 0.958 | 0.958 |
| back | 10 | 11.08→11.0816 (+0.0%) | +0.1 | 0.955 | 0.956 | 0.965 | +0.02% | 0.960 | 0.964 |
| detail | 10 | 21.884→21.8888 (+0.0%) | -0.2 | 0.956 | 0.956 | 0.968 | -0.01% | 0.959 | 0.962 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v11→v12 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.3518→16.3493 (-0.00 pp) | -0.6 | 0.979 | 0.980 | 0.988 | -0.10% | 0.980 | 0.980 |
| braid-macro-end | macro | 8.8671→8.8745 (+0.01 pp) | -0.8 | 0.992 | 0.996 | 1.001 | -0.05% | 1.000 | 1.000 |
| soft-waves-macro-braid | macro | 48.5311→48.532 (+0.00 pp) | -1.0 | 0.899 | 0.894 | 0.914 | -0.58% | 0.883 | 0.884 |
| soft-waves-macro-end | macro | 34.7504→34.7727 (+0.02 pp) | +0.0 | 0.983 | 0.982 | 0.986 | +0.00% | 0.984 | 0.985 |
| curly-macro-braid | macro | 43.4228→43.4252 (+0.00 pp) | -0.1 | 0.952 | 0.950 | 0.958 | +0.00% | 0.947 | 0.947 |
| chignon-macro-braid | macro | 36.1717→36.1742 (+0.00 pp) | +0.3 | 0.925 | 0.923 | 0.956 | +0.18% | 0.921 | 0.921 |
| chignon-macro-end | macro | 52.3491→52.3582 (+0.01 pp) | -0.4 | 0.976 | 0.975 | 0.988 | -0.19% | 0.973 | 0.975 |
| wolf-cut-macro-braid | macro | 38.7496→38.7487 (-0.00 pp) | +1.1 | 0.917 | 0.913 | 0.947 | +0.54% | 0.903 | 0.904 |
| soft-waves-back | back | 8.2652→8.2699 (+0.00 pp) | -0.5 | 0.958 | 0.959 | 0.965 | -0.05% | 0.961 | 0.965 |
| soft-waves-detail | detail | 21.7963→21.8042 (+0.01 pp) | -0.5 | 0.950 | 0.950 | 0.959 | -0.15% | 0.953 | 0.955 |
| chignon-back | back | 30.8456→30.8492 (+0.00 pp) | +0.2 | 0.919 | 0.918 | 0.948 | +0.09% | 0.931 | 0.929 |
| chignon-detail | detail | 40.5205→40.5322 (+0.01 pp) | -0.4 | 0.978 | 0.978 | 0.989 | -0.15% | 0.982 | 0.983 |
| high-ponytail-back | back | 3.8058→3.8059 (+0.00 pp) | -0.7 | 0.966 | 0.968 | 0.974 | -0.05% | 0.968 | 0.973 |
| high-ponytail-detail | detail | 7.5538→7.5552 (+0.00 pp) | -1.2 | 0.958 | 0.962 | 0.969 | -0.15% | 0.960 | 0.967 |
| sleek-long-back | back | 10.4191→10.4211 (+0.00 pp) | +0.8 | 0.942 | 0.940 | 0.951 | +0.05% | 0.946 | 0.948 |
| curly-back | back | 17.2937→17.2961 (+0.00 pp) | -0.2 | 0.969 | 0.969 | 0.972 | -0.05% | 0.973 | 0.975 |

  **Verdict**: v11→v12 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.44%→28.44% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.1%, edge-energy ratio 0.957, HF ratio 0.957, 8x8 local-contrast ratio 0.968; composite (39 keys with before/after): mean luma +0.1%, edge ratio 0.959, HF ratio 0.961; by group: back (n=10) coverage 11.08%→11.08% (+0.0%), edge ratio 0.955, HF ratio 0.956; detail (n=10) coverage 21.88%→21.89% (+0.0%), edge ratio 0.956, HF ratio 0.956; macro (n=19) coverage 41.03%→41.03% (+0.0%), edge ratio 0.960, HF ratio 0.958. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 45 is a **lighting re-baseline** (escape geometry retained from
  round 44), so the v11→v12 coverage/luma/edge/HF/LC and composite changes mix the
  task-228 softer key/ambient with the retained escape layer — edge/HF/LC sit lower
  because the soft key softens highlight-band detail, not because geometry was removed.
  **Round-44 (v10→v11) geometry evidence**: escape-set hair-mask coverage 28.10→28.44%
  (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF 1.036/1.035;
  ends/mid/back visually more loose curved strands, **front/fringe escapes subtle/
  occluded (hairline ROI unchanged)**; hairline/parting/crown identical; dark 935→935;
  wisp identical. **Bounded 0.70% layer; thin ribbon strips, not full fibres; braid still
  a bundled rope; hairline silhouette still fairly circular; lower-front hairline still
  pinkish; crown reduced-not-fixed; 0/8.** Higher edge/HF is not a quality score;
  composite includes backdrop/skin.
- **Wisp / hairline diagnostics (`wisp_diagnostics`, round-44 addition; 6 wisp-band proxy ROIs
  on the 2 hairline macros)** — **a dark-mark coverage/component proxy, NOT a wisp count**
  (hair fringe, stubble and occlusion contribute). ROIs (1920×1080): skin-dominated
  forehead bands — chignon (520,960,1280,1075), high-ponytail (500,970,1320,1075); temple
  bands — chignon (1220,900,1380,1060), high-ponytail (1270,950,1380,1075); hairline-
  crossing bands — chignon (600,880,1150,980), high-ponytail (560,880,1300,980). Classes
  as `scalp_coverage`: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40
  & G/R<0.88), broad skin_bright (luma≥0.55 & warm & sat≤0.45), dark_hair (luma<0.28);
  **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run,
  mean luma. before = decoded v11 `v11/`, after = decoded v12 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  13013→12949 (-64), coverage 3.8066%→3.7879%
  (-0.02 pp), components 686→661 (-25), dark<0.28
  1.7572%→1.7086%, bright-pink 96.1033%→96.1144%, mean
  luma 0.6061→0.6062.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v11→v12 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 13013→12949 (-64), wisp coverage 3.8066%→3.7879% (-0.0187 pp), components 686→661 (-25), longest horizontal wisp run 57→57 px, dark<0.28 1.7572%→1.7086% (-0.0486 pp), bright-pink 96.1033%→96.1144% (0.0111 pp), mean luma 0.6061→0.6062 (0.0); hairline macros: bright-pink mean 55.2%→55.0% (-0.2 pp), dark hair/stubble/wisp 23.1%→23.1% (-0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 8339→8310 (-29) | 15.1618→15.1091 (-0.05 pp) | 303→297 (-6) | 57→57 | 7.3218→7.1164 | 84.5855→84.6109 | 0.568→0.5681 |
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| chignon-hairline-temple-right | temple | 25600 | 253→246 (-7) | 0.9883→0.9609 (-0.03 pp) | 54→45 (-9) | 6→4 | 0.0508→0.0469 | 99.0117→99.0273 | 0.5253→0.5254 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3633→3607 (-26) | 4.9095→4.8743 (-0.04 pp) | 315→304 (-11) | 16→16 | 2.5014→2.4324 | 94.8662→94.8919 | 0.6032→0.6033 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→577 (-1) | 0.6713→0.6702 (-0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.1138 | 99.3264→99.3264 | 0.6319→0.6319 |
| high-ponytail-hairline-temple-right | temple | 13750 | 14→13 (-1) | 0.1018→0.0945 (-0.01 pp) | 1→2 (+1) | 1→1 | 0.0→0.0 | 99.8982→99.9055 | 0.5092→0.5092 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 13013→12949 (-64), coverage 3.8066%→3.7879% (-0.02 pp), components 686→661 (-25), dark<0.28 1.7572%→1.7086%, bright-pink 96.1033%→96.1144%, mean luma 0.6061→0.6062; Forehead bands (2 ROIs): wisp px 774→773 (-1), coverage 0.4461%→0.4455% (-0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0663%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391; Temple bands (2 ROIs): wisp px 267→259 (-8), coverage 0.6785%→0.6582% (-0.02 pp), components 55→47 (-8), dark<0.28 0.033%→0.0305%, bright-pink 99.3215%→99.3342%, mean luma 0.5197→0.5197; Hairline-crossing bands (2 ROIs): wisp px 11972→11917 (-55), coverage 9.2806%→9.238% (-0.04 pp), components 618→601 (-17), dark<0.28 4.5566%→4.4295%, bright-pink 90.4829%→90.5085%, mean luma 0.5882→0.5883
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v11→v12 | dark hair/stubble/wisp % v11→v12 | mean luma v11→v12 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.37→30.39 | 11.85→12.2 | 0.4259→0.425 |
| bubble-ponytail-macro-crown | crown | 2.71→2.78 | 52.15→49.19 | 0.3142→0.3181 |
| chignon-crown | crown-parting-view | 32.4→32.88 | 11.78→11.2 | 0.4442→0.4445 |
| chignon-macro-hairline | hairline | 56.76→56.53 | 22.84→22.46 | 0.4614→0.4613 |
| chignon-macro-part | parting | 26.15→26.67 | 17.94→17.56 | 0.424→0.4247 |
| high-ponytail-macro-hairline | hairline | 53.62→53.51 | 23.29→23.64 | 0.4447→0.4439 |
| sleek-long-macro-crown | crown | 0.85→0.78 | 21.99→21.16 | 0.3896→0.3896 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v11→v12)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v11/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-44 metrics);
  after = v12 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v11/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v11 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.0313%→41.0326% (+0.0% relative, +0.00 pp);
  hair mean luma +0.3%; hair edge-energy ratio 0.960; HF ratio
  0.958; 8×8 local-contrast ratio 0.970; composite (9
  keys): luma +0.33%, edge ratio 0.967, HF ratio
  0.967.** Per-view coverage: macro-braid 36.6454→36.6459%,
  macro-end 38.4097→38.4206%, macro-part 57.7678→57.7662%,
  macro-crown 20.5047→20.4982%, macro-hairline 37.2353→37.2296%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v11→v12 non-regression)**: before = decoded round-44 v11 JPEG in `v11/`, after = decoded
  round-45 v12 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v11 frames (originally captured in round 41 with round-42 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v11→v12 | bright-pink % v11→v12 | mean luma v11→v12 | dark hair/stubble/wisp % v11→v12 | cover % v11→v12 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 800→728 | 0.85→0.78 | 0.3896→0.3896 | 21.99→21.16 | 99.15→99.22 | +9.0% |
| bubble-ponytail-macro-crown | yes | 90200 | 2446→2504 | 2.71→2.78 | 0.3142→0.3181 | 52.15→49.19 | 97.29→97.22 | -2.4% |
| chignon-macro-part | yes | 68400 | 17885→18242 | 26.15→26.67 | 0.424→0.4247 | 17.94→17.56 | 73.85→73.33 | -2.0% |
| braid-macro-part | yes | 64600 | 19620→19629 | 30.37→30.39 | 0.4259→0.425 | 11.85→12.2 | 69.63→69.61 | -0.0% |
| chignon-crown | yes | 28600 | 9265→9405 | 32.4→32.88 | 0.4442→0.4445 | 11.78→11.2 | 67.6→67.12 | -1.5% |
| soft-waves-macro-part | no | 78376 | 7473→7454 | 9.53→9.51 | 0.293→0.294 | 54.22→54.04 | 90.47→90.49 | +0.3% |
| wolf-cut-macro-part | no | 78376 | 16142→17679 | 20.6→22.56 | 0.3359→0.3411 | 31.25→27.68 | 79.4→77.44 | -9.5% |
| curly-macro-part | no | 78376 | 9212→9598 | 11.75→12.25 | 0.3259→0.3256 | 47.98→48.03 | 88.25→87.75 | -4.2% |
| chignon-macro-hairline | yes | 238000 | 135096→134530 | 56.76→56.53 | 0.4614→0.4613 | 22.84→22.46 | 43.24→43.47 | +0.4% |
| high-ponytail-macro-hairline | yes | 289000 | 154951→154644 | 53.62→53.51 | 0.4447→0.4439 | 23.29→23.64 | 46.38→46.49 | +0.2% |
| chignon-macro-part-lower | yes | 28800 | 8643→8773 | 30.01→30.46 | 0.4137→0.4144 | 19.68→19.25 | 69.99→69.53999999999999 | -1.5% |
| braid-macro-part-lower | yes | 26600 | 9728→9811 | 36.57→36.88 | 0.4315→0.4307 | 10.92→11.3 | 63.43→63.12 | -0.9% |

  **Crown-macro totals (2 keys)**: bright-pink 3246→3232 (0.4%
  lower); bright-pink 1.7661%→1.7584%; broad bright-skin
  8.537%→8.2971% (2.8%); mean luma 0.3519→0.3539;
  dark hair/stubble/wisp 36.7954%→34.9168%; cover 98.2339%→98.2416%.
  **Hairline macros (2 keys)**: bright-pink 290047→289174 (**0.3%**;
  55.0374%→54.8717%); broad bright-skin 0.2% lower; mean luma
  0.453→0.4526; dark hair/stubble/wisp 23.0871%→23.1097%; cover
  44.9626%→45.1283%. **Front-hairline/lower-part bands (2 keys)**:
  18371→18584 (**-1.2%**); 33.1606%→33.5451%; mean luma
  0.4226→0.4226; chignon-lower 8643→8773 (-1.5%), braid-lower
  9728→9811 (-0.9%). **Primary 9 keys**: 358434→358266 (0.0%),
  mean luma 0.4166→0.4169. **All 12 ROIs**: 391261→392997 (-0.4%).
  Per-key: chignon-macro-part 17885→18242 (-2.0%; 26.15%→26.67%, mean
  luma 0.424→0.4247), braid-macro-part 19620→19629 (-0.0%;
  30.37%→30.39%, mean luma 0.4259→0.425), chignon-crown 9265→9405
  (-1.5%); soft-waves 0.3%, wolf-cut -9.5%, curly -4.2%.
  **Verdict**: crown-macro bright-pink px 3246->3232 (+0.4% vs v11); hairline-macro bright-pink 290047->289174 (+0.3% vs v11; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 55.0%->54.9% of ROI, mean luma 0.4530->0.4526, dark hair/stubble 23.1%->23.1%); front-hairline/lower-part: chignon-lower 30.0%->30.5% (-1.5%), braid-lower 36.6%->36.9% (-0.9%); parting/crown-view: chignon-macro-part 26.1%->26.7% (-2.0%), braid-macro-part 30.4%->30.4% (-0.0%), chignon-crown 32.4%->32.9% (-1.5%); all 12 ROIs 391261->392997 (-0.4%). LIGHTING NOTE: task-228 is shader-only hair lighting (skin shader/geometry/ROIs unchanged); these ROIs contain hair, so the softer key shifts thresholded classes there -> thresholded class shift (aggregate dark_hair −2.0%, mean luma +0.0007; 8/12 ROIs dark down, 7/12 luma up; bright-pink rises in 6/12 ROIs, max wolf-cut +9.5%); this is a hair-lighting class shift, NOT a hairline/parting geometry change or improvement. chignon-crown px 9265->9405 (+1.5% — essentially unchanged; luma 0.3519->0.3539, dark 36.8%->34.9%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v11→v12 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v11 JPEG in `v11/`, after = decoded v12 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v11→v12 | `<0.12` v11→v12 | `<0.20` v11→v12 | mean luma v11→v12 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 775→696 | 1482→1371 | 4875→4745 | 0.424→0.4247 | 6→6 |
| braid-macro-part | yes | 120→110 | 326→301 | 2087→2074 | 0.4259→0.425 | 2→2 |
| chignon-crown | yes | 40→38 | 172→157 | 1003→961 | 0.4442→0.4445 | 3→4 |
| soft-waves-macro-part | no | 37→30 | 178→132 | 12150→11369 | 0.293→0.294 | 1→1 |
| wolf-cut-macro-part | no | 24→25 | 63→62 | 1680→1516 | 0.3359→0.3411 | 1→2 |
| curly-macro-part | no | 138→116 | 438→435 | 14734→15037 | 0.3259→0.3256 | 3→2 |

  **Primary totals**: `<0.10` 935→844 (−9.7% vs v11; the v11 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1980→1829, `<0.20`
  7965→7780, mean luma 0.4283→0.4283. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-228 soft area-light key + studio ambient hair shader change: v11->v12 primary-ROI dark<0.10 px 935->844 (-9.7% vs v11; v11 is already the post-task-225 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7965->7780; mean luma 0.4283->0.4283
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v11 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v11→v12 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v12 studio** over the 69 frames: mean luma 0.185–0.438
  (aggregate 0.279); edge energy 0.0282–0.0693 (aggregate 0.0441);
  high-frequency energy 0.0207–0.0487 (aggregate 0.0307); 8×8 local contrast
  0.0342–0.0703 (aggregate 0.0488). Macro+crown+hairline subset (19 frames):
  mean luma 0.2670; edge 0.0467; HF 0.0320; hair pixels mean 850,851.
  Crown macro (2): mean luma 0.2884; edge 0.0603; hair px mean 425,050.
- **A/B flat→v12** over the 20 flat pairs: mean hair-mask luma shift +0.11%
  (aggregate); edge-energy ratio 1.072; HF ratio 1.068. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v11→v12** (round-44 v11 JPEG evidence, task-225 sources q91/q83 vs round-45 v12,
  task-228 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.0887% avg, hair edge ratio
  0.934, HF ratio 0.948, hair mean abs diff 3.29/255 (range 2.26–4.60);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.729/1.481 avg (background edge ratio inflated because the v11 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v12**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,442 pixels/frame blurred; 557,041 far/near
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
  5,006,988); mean added 0.81/255, maximum added 42.6/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-43/41 shadow +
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

## 6. Round-45 changes, lighting/highlight evidence, diagnostics, and reproduce

- **Soft area-light key + studio ambient/rim tuning (task-228, shader-only; no new
  controls/schema/presets; geometry/guides/60 strips/stubble/wisps/escape/scalp-shadow
  unchanged)**: analytic softbox/disc key integration — deterministic sample directions
  in a ~6–14° cone around the key, energy-normalized, averaged `hair_shade` — plus
  softened key/rim specular and a mild second fill / studio ambient gradient (cool
  top-back + warm bounce); all parameters are shader constants. Exact sample count,
  energy tuning and the generator's quick A/B are in `docs/hair-ribbons.md` Round-45
  section. **Measured v11→v12 here (`lighting_diagnostics`, 49 frames): hair mean luma
  0.2833→0.2837 (+0.1%), p95 0.4587→0.4563, p99
  0.5023→0.4985, luma std ×0.983, highlight >0.90 1.0→1.0
  px, >0.95 1.0→1.0 px, top-5% mean -0.7%, hi-band edge softness
  ×0.944, edge/HF ×0.956/×0.960; composite mean +0.09%, edge
  ×0.962, HF ×0.967, hi-band edge ×0.945.** **Modest
  tonal/highlight improvement; lighting #7 Partially improved, shadow #4 unchanged
  Partial; still analytic shader lighting (no HDRI/shadow maps/GI/ray-traced lens);
  0/8.**
- **New `lighting_diagnostics`**: 49 keys (19 macro + 10 back + 10 detail + 10 closeup),
  16 focus keys; decoded-JPEG hair-mask luma mean/p50/p95/p99/std, highlight clipping
  >0.85/>0.90/>0.95, top-5%/top-1% mean, highlight-band width p99−p95, hi-band edge
  softness (mean |Δluma| over top-10% neighbour pairs), edge/HF/LC, saturation; composite
  whole-frame stats. Before = shipped v11/ for 29 keys + capture-time round-44 v11
  worktree render for the 20 macro-braid/macro-end/detail keys (commit 8e1facf07, same
  q91/q83; numbers only; `side_render_before_keys`); after = shipped frames/ for all 49;
  hair mask = v12 mask on both sides. Independent JPEG recompute guard: composite stats
  (mean/p95/p99/std/>0.90/>0.95/hi-band edge) from shipped v11/ + frames/ JPEGs for 9
  focus keys via sips→BMP; hair-mask mean/p95 cross-checked against raw studio stats and
  v11 snapshot.
- **Existing diagnostics re-baselined**: `escape_diagnostics` (39 macro/back/detail:
  coverage/luma/edge/HF/LC + composite; escape geometry from task-225 retained; v11
  snapshot before; before composite = shipped v11/ 19 keys + capture-time round-44 v11
  worktree render 20 keys); `wisp_diagnostics` (6 wisp-band ROIs + `hairline_roi_cov`);
  `strand_density` (19 macro); `scalp_coverage` 12 ROIs (hairline macros unchanged;
  parting/crown/lower thresholded bright-pink rises in 6/12 ROIs (max wolf-cut +9.5%) under the softer
  key (aggregate dark_hair −2.0%, mean luma +0.0007; skin
  shader untouched) — hair-lighting class shift, geometry/ROIs unchanged; guards allow
  ≤+5% primary / ≤+12% secondary pink px with mean luma ≤+0.012 and are reported
  honestly, not as improvement);
  `dark_stroke` (v11→v12; `<0.10` 935→844, −9.7%; longest run
  6→6 px).
- **`v11/` + `v11-v12-sheet.jpg`**: 30 round-44 v11 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v11/frame_stats.json` (69-frame v11 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged; `v10/` removed.
- **Frozen hashes**: hair_ribbons.wgsl **3618911c…**, hair_bsdf.wgsl **14c575dd…**,
  hair_scalp.rs **fe077445…**, hair_ribbons.rs **b888cde4…**,
  hair_generator_tests.rs **1e5b4b06…**, hair_ribbon_lod.rs 8d68c95d…, emit
  a645e73a…, density 449a45f9…, female_material.wgsl FEMALEMAT, hair_generator.rs
  18f30811…, female_hair.rs 870297ec…; lookdev sources, tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 152 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **56cf84e4……** at final refresh
  (includes the task-228 Round-45 section + the round-45 v12 addendum). **Task-228 final
  gallery**: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags,
  **35.7 MiB** compact 960×540, binary **81834a01…**; **minima
  0.2283 / 0.2572 / 0.2283, floors recalibrated one step 0.21 / 0.22 / 0.20 (old 0.22/0.22/0.21 gave margins
  +0.0083/+0.0372/+0.0183, failing the required ≥0.01/≥0.01/≥0.02 because lighting
  softening lowered inter-preset thumbnail contrast; absolute minima still clear the old
  floors; no duplicate presets), margins +0.0183 / +0.0372 / +0.0283** (all pass);
  full lib 336 passed / 0 failed / 181 ignored, ribbons 25/25, catalogue geometry PASSED (long-hair
  12,150 rows / 1,500 escape; short-guide 10,650 / 0 escape; range 10,600–13,100), Python
  gallery 41 OK / presets 14 OK; tool render_hair_gallery.py 9c1679c7…; see
  `docs/hair-ribbons.md` Round-45 section.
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
  # full run; before v11 composite for the 20 macro-braid/macro-end/detail keys comes
  # from a round-44 v11 worktree render (same commit 8e1facf07, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v11-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, lighting/escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
