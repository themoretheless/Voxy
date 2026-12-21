# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 44, task-225/226; look-dev v11): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 44 (v11) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-225** sources: a new
**real-geometry escape-strand layer** of loose mid-guide-anchored strands (~1,200–1,800
strands; 15–45 mm; radius 0.04–0.11 mm; 3–6 segments; curl/bend/gravity; swept
along/away from the guide/tangent + outward; lighter pigment/exposure; tapered tip;
anchored at guide guide-node t (linear index interpolation, not arc length)≈0.3–0.98 and following the CURRENT solved guide point; no
face/ear/neck/eye poking) added to the round-43 root-anchored long wisps (1,950), round-42
60-strip thinner ribbons and the round-41/40 task-216/213 stubble + scalp-shadow layers.
Round 44 **adds `escape_diagnostics`** over 39 macro/back/detail frames (hair-mask
coverage % + hair-mask luma/edge/HF/local contrast; composite whole-frame luma/edge/HF)
and re-baselines `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and
`dark_stroke` to v10→v11. **Measured (v10→v11; escape set 39 frames): hair-mask coverage
28.1034%→28.4419% (+1.2% relative, +0.34 pp), hair mean luma
+0.4%, hair edge/HF ratios **1.005/1.005**, 8×8 LC 1.002; composite
mean luma +0.23%, edge ratio 1.036, HF ratio 1.035; by
group: macro coverage 40.59→41.0313% (edge 1.005,
HF 1.006), back 10.9502→11.08% (edge 1.001,
HF 1.000), detail 21.5319→21.884% (edge
1.008, HF 1.006).** **Honest outcome: the escape strands are
real geometry and visible as loose individual strands at fringe/ends/mid-length/
silhouette in the macro and back/detail close-ups; the measured coverage/edge/HF changes
are small (bounded layer), so silhouette/strand detail stays Partial — sparse thin ribbon
strips, not a full fibre layer/frizz halo; NOT fixed; 0/8.** Hairline/parting/crown
(v10→v11 non-regression; task-216 fix retained): crown -0.2%, chignon-macro-part
26.15%→26.15% (0.0%), braid-macro-part 30.37%→30.37% (0.0%),
chignon-crown 0.0%; lower bands chignon-lower 0.0%, braid-lower 0.0% (lower
totals 0.0%); hairline macros 0.0%; wisp-band proxy wisp<0.40 px
13013→13013 (+0), components 686→686
(+0). **Dark stroke still gone:** v10→v11 primary `<0.10` 935→935
(+0.0% vs v10; longest dark run 6→6 px; v5 pre-fix 8,085 history).
The plan remains to stop calling this work "photoreal" — historical names are kept for
continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v11 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-43 v10 before-frames in `v10/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v10/frame_stats.json` (v10 hair-mask snapshot); `v10-v11-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `escape_diagnostics`,
`wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.51 MiB**, 44
sources / 153 outputs; budget 37–40 MiB). Reference photos and credits:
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

- **v11 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-44 escape-strand geometry layer (task-225; source-only; no new controls/schema/
  presets; guide topology/60 strips/stubble/wisps/shadows unchanged)**: a new
  deterministic **escape-strand layer** (~1,200–1,800 loose strands) anchored along guide
  curves at arc **t≈0.3–0.98** (fringe/front, mid-length, ends), following the CURRENT
  solved guide position at anchor t (two-pose/moved-guide test; follows pose/physics, not
  a rigid root); **15–45 mm; radius 0.04–0.11 mm; 3–6 segments; curl/bend/gravity; swept
  along/away from the guide/tangent + outward; lighter pigment/exposure; tapered tip;
  deterministic static seed; strict mask (no face/ear/neck/eye/nostril poking); bounded
  budget**. Exact counts/budget/source change and the generator's quick A/B are in
  `docs/hair-ribbons.md` Round-44 section. **Measured here (`escape_diagnostics`, 39
  macro/back/detail frames; before = `v10/frame_stats.json` snapshot + decoded v10 JPEG
  (or capture-time v10 side-render for the 20 macro-braid/macro-end/detail keys); after =
  v11): hair-mask coverage 28.1034%→28.4419% (+1.2% relative,
  +0.34 pp), hair mean luma +0.4%, hair edge/HF **1.005/1.005**,
  8×8 LC 1.002; composite mean luma +0.23%, edge **1.036**,
  HF **1.035**; macro group coverage 40.59→41.0313%
  (edge 1.005, HF 1.006); back 10.9502→11.08%
  (edge 1.001, HF 1.000); detail 21.5319→21.884%
  (edge 1.008, HF 1.006)**. Loose individual strands are visible
  at fringe/ends/mid-length/silhouette in the macro and back/detail close-ups (focus
  keys: braid-macro-braid/end, soft-waves back/detail, curly-macro-braid, chignon
  back/detail, high-ponytail back/detail); **the measured global coverage/edge/HF/LC
  changes are small** — the layer is bounded and its effect on whole-frame statistics is
  modest. **Honest read**: real geometry, but still **sparse thin ribbon strips**, not a
  full fibre layer/frizz halo; the braid is still a bundled rope; the hairline silhouette
  is still fairly circular; lower-front hairline still pinkish; crown reduced-not-fixed.
  **Escape/strand detail: modest, still Partial; NOT fixed; 0/8.**
- **Round-43 history (task-222; retained)**: round 43 added the root-anchored long-wisp layer: 1,950 wisps
  (front hairline/temple 1,050 / parting seam 500 / crown-whorl 400; 8–28 mm; radius
  0.045–0.13 mm; 3–6 segments; lighter pigment/exposure; tapered tip; anchored like
  stubble; no face/ear/neck; 21,388 wisp verts; 0.91% of total); measured v9→v10:
  wisp-band proxy wisp<0.40 px +11.7%, components +41.4% (hairline-crossing +1,241;
  temple +122; clean forehead bands unchanged), hairline bright-pink modest drop
  (chignon 57.68→56.76%, high-ponytail 55.44→53.62%), dark 1,075→935, hair edge/HF
  1.006/1.006; **modest, still Partial; 0/8**.
- **Round-42 history (task-219; retained)**: 60 ribbon strips/guide (was 48; all 60
  followers sampled at Full; each 0.848× width; total strip width 1.06×; LOD 60/30/15/5/3
  with nested slots + `root_strip()`; ribbon verts 2,273,040 + 61,800 stubble = 2,334,840,
  +24.2%), shadow mix part 0.84 / front 0.56 / temple 0.52 / cap 0.76. v8→v9: hair-mask
  coverage 40.20→40.43% (+0.56% rel), luma +0.6%, hair edge/HF 0.998/0.996
  (flat/slightly lower), composite ~1.000; the generator's Laplacian +0.4–1.4% on
  chignon/curly/soft-waves — a **modest/subtle** strand improvement, still flat ribbon
  strips and a bundled rope; 0/8.
- **Round-41/42 hairline/parting context (task-216; retained)**: whorl cluster-bias fix
  (near-whorl clusters 2–3 stubs), STUB_TARGET 8,000, seam 1.8, lower-front/temple +2.4,
  700 dedicated baby-hair wisps (3.1–8.0 mm, radius 0.07–0.20 mm), extended scalp root
  shadow (centre-part band |x| 45 mm + soft lower-front rim 0.52, temple 0.48). **Measured
  v10→v11 (this lookdev's own 12 fixed ROIs; non-regression)**: crown macros
  3239→3246 px (**-0.2%**), 1.7622%→1.7661%, mean luma
  0.3519→0.3519; **parting** chignon-macro-part 17885→17885
  (**0.0%**), bright-pink 26.15%→26.15%, mean luma 0.424→0.424;
  braid-macro-part 19620→19620 (**0.0%**), 30.37%→30.37%, mean luma
  0.4259→0.4259; chignon-crown 9265→9265 (0.0%); **front-hairline/
  lower-part bands** chignon-lower 8643→8643 (0.0%), braid-lower
  9728→9728 (0.0%), lower totals 18371→18371 (**0.0%**);
  **hairline macros** 290047→290047 (**0.0%**; 55.0374%→55.0374%)
  and dark hair/stubble/wisp 23.0871%→23.0871%; soft-waves 3.0%, wolf-cut
  3.7%, curly -0.0%; primary-9 358427→358434 (-0.0%); all-12
  392103→391261 (0.2%). **Residuals**: lower-front hairline still pinkish;
  baby-hair/long wisps sparse; hairline silhouette fairly circular; crown
  reduced-not-fixed; 0/8.
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**: the
  thick dark zigzag at the parting was NOT hair. With ALL ribbons+stubble hidden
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
  1,075→935 (−13.0%), run 6→6 px; no new band. **Round-44 v10→v11 non-regression**
  (v10 = post-task-222 fixed baseline; escape strands are thin light-exposed geometry
  that can add dark px): primary `<0.10` **935→935 (+0.0% vs v10; far below
  the v5 pre-fix 8,085)**, `<0.12` 1980→1980, `<0.20` 7965→7965,
  mean luma 0.4283→0.4283; chignon-macro-part 775→775, braid-macro-part
  120→120, chignon-crown 40→40. Longest continuous `<0.10`
  horizontal dark run (a band/rope would be long; stubble/wisp/escape dashes short):
  **6→6 px** — no new black band; the dark zigzag remains gone; no
  −100% claim.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-40
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-41 body-UV/eye-branch
  root-cause fix. Round-38 source polish remains: soft tip alpha **works** but
  recedes visible ends (hair-mask coverage −8.7% soft-waves-macro-end, −5.8%
  braid-macro-end; ends recede ~7% frame height); braid 6-sub-fibre change is
  **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle);
  flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38×
  amplitude). Stubble baseline before task-213 (round 37): 5,600 clustered stubs
  (1–3-stub clusters); tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m². Task-216 changed these hairline/seam/cluster
  rules as above; task-219 changed the strip count/width (60 strips, thinner); task-222 added the long-wisp layer; task-225 adds the escape-strand layer.
- **v10-before and v10-v11 sheet are NOT a post A/B**: post parameters are identical in
  v10 and v11; **both are q91 base / q83 macro** (same JPEG quality settings), so `v10/`
  vs v11 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.2823%, hair edge ratio 0.974, HF ratio 0.985, hair mean abs diff
  3.15/255 (range 2.25–4.31); background mean abs diff 0.48/255,
  background edge/HF ratios 2.036/1.677 avg. **Background caveat**: the v10
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v10 frames — originally
  captured in round 41 with round-41 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-225 long-wisp geometry layer; post is unchanged from
round 36 (round-43 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 44, after task-225 escape-strand geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-44 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest improvement from long wisps + escape strands; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps retained. **NEW round-44 task-225 escape-strand layer**: ~1,200–1,800 mid-guide-anchored loose strands (t≈0.3–0.98; 15–45 mm; radius 0.04–0.11 mm; 3–6 segments; curl/bend/gravity; swept along/away from guide/tangent + outward; lighter pigment/exposure; tapered tip; follows the current solved guide point; no face/ear/neck/eye poking). **Measured (`escape_diagnostics`, 39 macro/back/detail frames; before v10/ snapshot+JPEG → after v11)**: hair-mask coverage 28.1034%→28.4419% (+1.2% relative, +0.34 pp), hair mean luma +0.4%, hair edge/HF **1.005/1.005**, 8×8 LC 1.002; composite mean luma +0.23%, edge 1.036, HF 1.035. By group: macro coverage 40.59→41.0313% (edge 1.005, HF 1.006); back 10.9502→11.08% (edge 1.001, HF 1.000); detail 21.5319→21.884% (edge 1.008, HF 1.006). Focus keys (braid-macro-braid/end, soft-waves back/detail, curly-macro-braid, chignon back etc.) in §4. **Loose individual strands are visible at fringe/ends/mid-length/silhouette in the macro and back/detail close-ups**, but the measured global changes are **small** (bounded layer) and the strands remain **sparse thin ribbon strips, not a full fibre layer/frizz halo**; the 60 strips are still flat ribbons and the braid still reads as a **bundled rope**; painted gaps/highlights; no per-fibre silhouette/split ends. **Modest improvement; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; much denser wisp/escape/fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); long wisps + escape strands present but sparse; hairline/parting pink reduced vs v10, crown/parting reduced NOT fixed; still not met** | **Dark zigzag** (pre-existing "dark crossing ribbon stroke"): proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 44 keeps it gone: v10→v11 935→935 (+0.0%), longest continuous dark run 6→6 px, `<0.20` 7965→7965; no new black band. **Hairline/parting/crown (v10→v11 non-regression; escape strands at lengths/ends + retained task-216/222 layers):** **crown** 3239→3246 (-0.2%), 1.7622%→1.7661%; **parting** chignon-macro-part bright-pink 26.15%→26.15% (0.0%), braid-macro-part 30.37%→30.37% (0.0%), chignon-crown 0.0%; **front-hairline/lower-part bands** chignon-lower 30.01%→30.01% (0.0%), braid-lower 36.57%→36.57% (0.0%), lower totals 0.0%; **hairline macros** 290047→290047 (0.0%; bright-pink 55.0374%→55.0374%), dark hair/stubble/wisp 23.0871%→23.0871%; **wisp-band proxy** (6 forehead/temple/hairline-crossing ROIs): wisp<0.40 px 13013→13013 (+0), components 686→686 (+0), dark<0.28 1.7572%→1.7572%. Baby-hair wisps (700), long wisps (1,950) and escape strands (~1,200–1,800) are **present but sparse/strip-like**; the lower front hairline is **still pinkish**, hairline silhouette still fairly circular, scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; escape strands help a little; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. **Round-44 escape strands** add real loose strands along mid-guide/ends/silhouette: `escape_diagnostics` over 39 macro/back/detail frames shows hair-mask coverage 28.1034%→28.4419% (+1.2%), hair edge/HF 1.005/1.005; back (silhouette) group coverage 10.9502→11.08% (edge 1.001, HF 1.000), detail 21.5319→21.884% (edge 1.008, HF 1.006) — **small, consistent with a bounded sparse layer**; visible as individual loose strands in macro/back/detail close-ups. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain. **Partial; modest, NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-42/41 add a localised **scalp root-shadow colour blend** (crown/whorl + extended hairline/temple + lower centre-part; round-44 slightly strengthens it: part 0.84, front 0.56, temple 0.52, cap 0.76 — a skin-colour blend, not a light-transport model; no cast shadows from the denser stubble or baby hairs). Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-39 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-222); round-44 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | 2 `macro-hairline` + 15 macro + 2 crown macros (24 deg, 0.27–0.72 m; hairline ~0.35 m) + round-36 depth-CoC DOF (all 69 frames, 0 hair px blurred; mean 1,482,437 px/frame; 557,044 far/near non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 0–149 px; crown macro 199,893 non-hair subject px; hairline macro foreground face in focus 0 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform; 5 DOF keys/10 maps. Round-42 strand change does not touch post/lighting. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 44 adds the task-225 mid-guide escape-strand
layer and `escape_diagnostics`. **Escape set (39 macro/back/detail frames; v10→v11):
hair-mask coverage 28.1034%→28.4419% (+1.2%, +0.34 pp), hair
mean luma +0.4%, hair edge/HF 1.005/1.005, 8×8 LC 1.002; composite
mean luma +0.23%, edge 1.036, HF 1.035; macro coverage
40.59→41.0313% (edge 1.005, HF 1.006),
back 10.9502→11.08% (edge 1.001, HF 1.000),
detail 21.5319→21.884% (edge 1.008, HF
1.006).** **Loose escape strands are real geometry and visible as individual
strands at fringe/ends/mid-length/silhouette in macro and back/detail close-ups — but
the measured global coverage/edge/HF/LC changes are small (bounded layer) and the
strands remain sparse thin ribbon strips, not a full fibre layer/frizz halo; strand
detail stays Partial; NOT fixed.** Hairline/parting/crown (v10→v11 non-regression;
task-216/222 fixes retained): **crown** 3239→3246 (-0.2%),
1.7622%→1.7661%; **parting** chignon-macro-part 26.15%→26.15%
(0.0%), braid-macro-part 30.37%→30.37% (0.0%), chignon-crown 0.0%;
**front-hairline/lower-part bands** chignon-lower 0.0%, braid-lower 0.0%, lower
totals 0.0%; **hairline macros** 290047→290047 (0.0%;
55.0374%→55.0374%), dark hair/stubble/wisp 23.0871%→23.0871%; **wisp-band
proxy** wisp<0.40 px 13013→13013 (+0), components
686→686 (+0). Lower front hairline still pinkish;
hairline silhouette still fairly circular; **crown patch stays reduced, not fixed.**
**The dark zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair);
v10→v11 primary `<0.10` 935→935 (+0.0%; far below the v5 pre-fix 8,085),
longest continuous dark run 6→6 px (no new black band), `<0.20`
7965→7965; chignon-macro-part 775→775, braid-macro-part
120→120, chignon-crown 40→40. **Flyaways** remain subtle
(MAD 0.93/255, 1.49% px >8; long straight criss-cross strips unchanged); **tips** fade
into finer wisps but recede visible ends (−8.7%/−5.8% coverage; ~7% frame height) and
still read pale at grazing angles; **head/skin/eyes** not met (generated eyes active;
pore/microheight/roughness atlas data verified reaching the body shader; mannequin
skin/scalp/temple exposed by macros; scalp shadow is a colour blend, not follicles);
shadow/translucency approximate; colour partial; composition/lighting partial;
**reference match not met** (8 boards, uncalibrated, no perceptual score). The verdict
is unchanged: **stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 44. Each board has the
v11 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v11: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v11: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v11: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v11: bright-pink 26.15%→26.15%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v11 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v11 A/B (`ab_flat`), v10→v11 source-change (`v10_vs_v11`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke` and `scalp_coverage` ROI diagnostics, reference records and bloom/halation
stats are included.

- **Escape / silhouette diagnostics (`escape_diagnostics`, new round 44; 39
  macro/back/detail frames)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v10/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-43 metrics), after = v11 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v10/<key>.jpg` for the
  19 keys with kept v10 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-43 v10 worktree render** (same commit d389a8ddc, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1034%→28.4419% (+1.2% relative,
  +0.34 pp); hair mean luma +0.4%; hair edge-energy ratio 1.005,
  HF ratio 1.005, 8×8 local-contrast ratio 1.002; composite (39 keys): mean luma
  +0.23%, edge ratio 1.036, HF ratio 1.035.**
  **By group**:

  | group | frames | hair coverage % v10→v11 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.59→41.0313 (+1.1%) | +0.5 | 1.005 | 1.006 | 1.003 | +0.26% | 1.035 | 1.036 |
| back | 10 | 10.9502→11.08 (+1.2%) | +0.2 | 1.001 | 1.000 | 1.000 | +0.10% | 1.030 | 1.027 |
| detail | 10 | 21.5319→21.884 (+1.6%) | +0.6 | 1.008 | 1.006 | 1.004 | +0.31% | 1.045 | 1.042 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v10→v11 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 15.9041→16.3518 (+0.45 pp) | +1.3 | 1.018 | 1.017 | 1.014 | +0.41% | 1.105 | 1.102 |
| braid-macro-end | macro | 8.0828→8.8671 (+0.78 pp) | +5.7 | 1.021 | 1.032 | 1.012 | +0.36% | 1.162 | 1.153 |
| soft-waves-macro-braid | macro | 48.3713→48.5311 (+0.16 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.09% | 1.010 | 1.010 |
| soft-waves-macro-end | macro | 33.1849→34.7504 (+1.57 pp) | +0.8 | 0.993 | 0.993 | 0.987 | +0.72% | 1.081 | 1.093 |
| curly-macro-braid | macro | 43.0969→43.4228 (+0.33 pp) | +0.3 | 1.000 | 1.000 | 1.000 | +0.24% | 1.024 | 1.023 |
| chignon-macro-braid | macro | 35.825→36.1717 (+0.35 pp) | +0.3 | 1.016 | 1.018 | 1.012 | +0.36% | 1.035 | 1.037 |
| chignon-macro-end | macro | 51.4531→52.3491 (+0.90 pp) | +1.4 | 1.048 | 1.052 | 1.040 | +1.43% | 1.096 | 1.099 |
| wolf-cut-macro-braid | macro | 38.5845→38.7496 (+0.17 pp) | +0.1 | 0.998 | 0.999 | 0.997 | +0.08% | 1.003 | 1.003 |
| soft-waves-back | back | 8.1419→8.2652 (+0.12 pp) | -0.2 | 1.001 | 1.001 | 1.000 | +0.05% | 1.032 | 1.032 |
| soft-waves-detail | detail | 21.5428→21.7963 (+0.25 pp) | -0.1 | 1.001 | 1.000 | 1.004 | +0.15% | 1.037 | 1.038 |
| chignon-back | back | 30.5659→30.8456 (+0.28 pp) | +0.2 | 1.012 | 1.013 | 1.008 | +0.27% | 1.030 | 1.030 |
| chignon-detail | detail | 39.6251→40.5205 (+0.90 pp) | +2.1 | 1.050 | 1.054 | 1.034 | +1.31% | 1.098 | 1.101 |
| high-ponytail-back | back | 3.7938→3.8058 (+0.01 pp) | -0.1 | 0.999 | 0.998 | 0.999 | +0.00% | 1.005 | 1.007 |
| high-ponytail-detail | detail | 7.5286→7.5538 (+0.03 pp) | -0.0 | 1.000 | 1.000 | 1.001 | +0.05% | 1.009 | 1.008 |
| sleek-long-back | back | 10.3473→10.4191 (+0.07 pp) | +0.2 | 1.003 | 1.000 | 1.000 | +0.05% | 1.020 | 1.016 |
| curly-back | back | 17.1172→17.2937 (+0.18 pp) | +0.2 | 1.000 | 1.000 | 1.001 | +0.15% | 1.031 | 1.031 |

  **Verdict**: v10→v11 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.10%→28.44% (+1.2% relative, +0.34 pp); hair-mask mean luma +0.4%, edge-energy ratio 1.005, HF ratio 1.005, 8x8 local-contrast ratio 1.002; composite (39 keys with before/after): mean luma +0.2%, edge ratio 1.036, HF ratio 1.035; by group: back (n=10) coverage 10.95%→11.08% (+1.2%), edge ratio 1.001, HF ratio 1.000; detail (n=10) coverage 21.53%→21.88% (+1.6%), edge ratio 1.008, HF ratio 1.006; macro (n=19) coverage 40.59%→41.03% (+1.1%), edge ratio 1.005, HF ratio 1.006. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: the escape-strand layer is real geometry of bounded size; the measured
  coverage/luma/edge/HF/LC and composite changes are **small** — consistent with a
  sparse, bounded layer — and the loose individual strands are visible at fringe/ends/
  mid-length/silhouette in the macro and back/detail close-ups (focus keys incl.
  braid-macro-braid/end, soft-waves back/detail, curly-macro-braid, chignon back/detail,
  high-ponytail back/detail). They remain **thin ribbon strips, not a full fibre
  layer/frizz halo**; the braid is still a bundled rope; the hairline silhouette is still
  fairly circular; lower-front hairline still pinkish; crown reduced-not-fixed. Higher
  edge/HF is not a quality score; composite includes backdrop/skin.
- **Wisp / hairline diagnostics (`wisp_diagnostics`, round-43 addition; 6 wisp-band proxy ROIs
  on the 2 hairline macros)** — **a dark-mark coverage/component proxy, NOT a wisp count**
  (hair fringe, stubble and occlusion contribute). ROIs (1920×1080): skin-dominated
  forehead bands — chignon (520,960,1280,1075), high-ponytail (500,970,1320,1075); temple
  bands — chignon (1220,900,1380,1060), high-ponytail (1270,950,1380,1075); hairline-
  crossing bands — chignon (600,880,1150,980), high-ponytail (560,880,1300,980). Classes
  as `scalp_coverage`: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40
  & G/R<0.88), broad skin_bright (luma≥0.55 & warm & sat≤0.45), dark_hair (luma<0.28);
  **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run,
  mean luma. before = decoded v10 `v10/`, after = decoded v11 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  13013→13013 (+0), coverage 3.8066%→3.8066%
  (+0.00 pp), components 686→686 (+0), dark<0.28
  1.7572%→1.7572%, bright-pink 96.1033%→96.1033%, mean
  luma 0.6061→0.6061.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v10→v11 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 13013→13013 (0), wisp coverage 3.8066%→3.8066% (0.0 pp), components 686→686 (0), longest horizontal wisp run 57→57 px, dark<0.28 1.7572%→1.7572% (0.0 pp), bright-pink 96.1033%→96.1033% (0.0 pp), mean luma 0.6061→0.6061 (0.0); hairline macros: bright-pink mean 55.2%→55.2% (+0.0 pp), dark hair/stubble/wisp 23.1%→23.1% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 8339→8339 (+0) | 15.1618→15.1618 (+0.00 pp) | 303→303 (+0) | 57→57 | 7.3218→7.3218 | 84.5855→84.5855 | 0.568→0.568 |
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| chignon-hairline-temple-right | temple | 25600 | 253→253 (+0) | 0.9883→0.9883 (+0.00 pp) | 54→54 (+0) | 6→6 | 0.0508→0.0508 | 99.0117→99.0117 | 0.5253→0.5253 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 3633→3633 (+0) | 4.9095→4.9095 (+0.00 pp) | 315→315 (+0) | 16→16 | 2.5014→2.5014 | 94.8662→94.8662 | 0.6032→0.6032 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→578 (+0) | 0.6713→0.6713 (+0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.115 | 99.3264→99.3264 | 0.6319→0.6319 |
| high-ponytail-hairline-temple-right | temple | 13750 | 14→14 (+0) | 0.1018→0.1018 (+0.00 pp) | 1→1 (+0) | 1→1 | 0.0→0.0 | 99.8982→99.8982 | 0.5092→0.5092 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 13013→13013 (+0), coverage 3.8066%→3.8066% (+0.00 pp), components 686→686 (+0), dark<0.28 1.7572%→1.7572%, bright-pink 96.1033%→96.1033%, mean luma 0.6061→0.6061; Forehead bands (2 ROIs): wisp px 774→774 (+0), coverage 0.4461%→0.4461% (+0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0669%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391; Temple bands (2 ROIs): wisp px 267→267 (+0), coverage 0.6785%→0.6785% (+0.00 pp), components 55→55 (+0), dark<0.28 0.033%→0.033%, bright-pink 99.3215%→99.3215%, mean luma 0.5197→0.5197; Hairline-crossing bands (2 ROIs): wisp px 11972→11972 (+0), coverage 9.2806%→9.2806% (+0.00 pp), components 618→618 (+0), dark<0.28 4.5566%→4.5566%, bright-pink 90.4829%→90.4829%, mean luma 0.5882→0.5882
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v10→v11 | dark hair/stubble/wisp % v10→v11 | mean luma v10→v11 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.37→30.37 | 11.85→11.85 | 0.4259→0.4259 |
| bubble-ponytail-macro-crown | crown | 2.7→2.71 | 52.2→52.15 | 0.3142→0.3142 |
| chignon-crown | crown-parting-view | 32.4→32.4 | 11.78→11.78 | 0.4442→0.4442 |
| chignon-macro-hairline | hairline | 56.76→56.76 | 22.84→22.84 | 0.4614→0.4614 |
| chignon-macro-part | parting | 26.15→26.15 | 17.94→17.94 | 0.424→0.424 |
| high-ponytail-macro-hairline | hairline | 53.62→53.62 | 23.29→23.29 | 0.4447→0.4447 |
| sleek-long-macro-crown | crown | 0.86→0.85 | 22.01→21.99 | 0.3896→0.3896 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v10→v11)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v10/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-43 metrics);
  after = v11 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v10/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v10 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.59%→41.0313% (+1.1% relative, +0.44 pp);
  hair mean luma +0.5%; hair edge-energy ratio 1.005; HF ratio
  1.006; 8×8 local-contrast ratio 1.003; composite (9
  keys): luma +0.03%, edge ratio 1.006, HF ratio
  1.006.** Per-view coverage: macro-braid 36.3564→36.6454%,
  macro-end 37.3856→38.4097%, macro-part 57.4595→57.7678%,
  macro-crown 20.411→20.5047%, macro-hairline 37.1903→37.2353%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v10→v11 non-regression)**: before = decoded round-43 v10 JPEG in `v10/`, after = decoded
  round-44 v11 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v10 frames (originally captured in round 41 with round-41 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v10→v11 | bright-pink % v10→v11 | mean luma v10→v11 | dark hair/stubble/wisp % v10→v11 | cover % v10→v11 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 801→800 | 0.86→0.85 | 0.3896→0.3896 | 22.01→21.99 | 99.14→99.15 | +0.1% |
| bubble-ponytail-macro-crown | yes | 90200 | 2438→2446 | 2.7→2.71 | 0.3142→0.3142 | 52.2→52.15 | 97.3→97.29 | -0.3% |
| chignon-macro-part | yes | 68400 | 17885→17885 | 26.15→26.15 | 0.424→0.424 | 17.94→17.94 | 73.85→73.85 | +0.0% |
| braid-macro-part | yes | 64600 | 19620→19620 | 30.37→30.37 | 0.4259→0.4259 | 11.85→11.85 | 69.63→69.63 | +0.0% |
| chignon-crown | yes | 28600 | 9265→9265 | 32.4→32.4 | 0.4442→0.4442 | 11.78→11.78 | 67.6→67.6 | +0.0% |
| soft-waves-macro-part | no | 78376 | 7705→7473 | 9.83→9.53 | 0.2952→0.293 | 53.26→54.22 | 90.17→90.47 | +3.0% |
| wolf-cut-macro-part | no | 78376 | 16760→16142 | 21.38→20.6 | 0.3389→0.3359 | 29.75→31.25 | 78.62→79.4 | +3.7% |
| curly-macro-part | no | 78376 | 9211→9212 | 11.75→11.75 | 0.3259→0.3259 | 47.97→47.98 | 88.25→88.25 | -0.0% |
| chignon-macro-hairline | yes | 238000 | 135096→135096 | 56.76→56.76 | 0.4614→0.4614 | 22.84→22.84 | 43.24→43.24 | +0.0% |
| high-ponytail-macro-hairline | yes | 289000 | 154951→154951 | 53.62→53.62 | 0.4447→0.4447 | 23.29→23.29 | 46.38→46.38 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8643→8643 | 30.01→30.01 | 0.4137→0.4137 | 19.68→19.68 | 69.99→69.99 | +0.0% |
| braid-macro-part-lower | yes | 26600 | 9728→9728 | 36.57→36.57 | 0.4315→0.4315 | 10.92→10.92 | 63.43→63.43 | +0.0% |

  **Crown-macro totals (2 keys)**: bright-pink 3239→3246 (-0.2%
  lower); bright-pink 1.7622%→1.7661%; broad bright-skin
  8.5294%→8.537% (-0.1%); mean luma 0.3519→0.3519;
  dark hair/stubble/wisp 36.8237%→36.7954%; cover 98.2378%→98.2339%.
  **Hairline macros (2 keys)**: bright-pink 290047→290047 (**0.0%**;
  55.0374%→55.0374%); broad bright-skin 0.0% lower; mean luma
  0.453→0.453; dark hair/stubble/wisp 23.0871%→23.0871%; cover
  44.9626%→44.9626%. **Front-hairline/lower-part bands (2 keys)**:
  18371→18371 (**0.0%**); 33.1606%→33.1606%; mean luma
  0.4226→0.4226; chignon-lower 8643→8643 (0.0%), braid-lower
  9728→9728 (0.0%). **Primary 9 keys**: 358427→358434 (-0.0%),
  mean luma 0.4166→0.4166. **All 12 ROIs**: 392103→391261 (0.2%).
  Per-key: chignon-macro-part 17885→17885 (0.0%; 26.15%→26.15%, mean
  luma 0.424→0.424), braid-macro-part 19620→19620 (0.0%;
  30.37%→30.37%, mean luma 0.4259→0.4259), chignon-crown 9265→9265
  (0.0%); soft-waves 3.0%, wolf-cut 3.7%, curly -0.0%.
  **Verdict**: crown-macro bright-pink px 3239->3246 (-0.2% vs v10; non-regression); hairline-macro bright-pink 290047->290047 (+0.0% vs v10; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 55.0%->55.0% of ROI, mean luma 0.4530->0.4530, dark hair/stubble 23.1%->23.1%); front-hairline/lower-part: chignon-lower 30.0%->30.0% (+0.0%), braid-lower 36.6%->36.6% (+0.0%); parting/crown-view: chignon-macro-part 26.1%->26.1% (+0.0%), braid-macro-part 30.4%->30.4% (+0.0%), chignon-crown 32.4%->32.4% (+0.0%); all 12 ROIs 392103->391261 (+0.2%).
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v10→v11 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v10 JPEG in `v10/`, after = decoded v11 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v10→v11 | `<0.12` v10→v11 | `<0.20` v10→v11 | mean luma v10→v11 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 775→775 | 1482→1482 | 4875→4875 | 0.424→0.424 | 6→6 |
| braid-macro-part | yes | 120→120 | 326→326 | 2087→2087 | 0.4259→0.4259 | 2→2 |
| chignon-crown | yes | 40→40 | 172→172 | 1003→1003 | 0.4442→0.4442 | 3→3 |
| soft-waves-macro-part | no | 34→37 | 162→178 | 11462→12150 | 0.2952→0.293 | 1→1 |
| wolf-cut-macro-part | no | 23→24 | 59→63 | 1436→1680 | 0.3389→0.3359 | 2→1 |
| curly-macro-part | no | 138→138 | 437→438 | 14736→14734 | 0.3259→0.3259 | 3→3 |

  **Primary totals**: `<0.10` 935→935 (+0.0% vs v10; the v10 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1980→1980, `<0.20`
  7965→7965, mean luma 0.4283→0.4283. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-225 escape-strand geometry layer change: v10->v11 primary-ROI dark<0.10 px 935->935 (+0.0% vs v10; v10 is already the post-task-222 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7965->7965; mean luma 0.4283->0.4283
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v10 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v10→v11 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v11 studio** over the 69 frames: mean luma 0.184–0.438
  (aggregate 0.278); edge energy 0.0301–0.0738 (aggregate 0.0458);
  high-frequency energy 0.0214–0.0508 (aggregate 0.0319); 8×8 local contrast
  0.0356–0.0733 (aggregate 0.0502). Macro+crown+hairline subset (19 frames):
  mean luma 0.2662; edge 0.0486; HF 0.0334; hair pixels mean 850,825.
  Crown macro (2): mean luma 0.2862; edge 0.0652; hair px mean 425,185.
- **A/B flat→v11** over the 20 flat pairs: mean hair-mask luma shift +0.15%
  (aggregate); edge-energy ratio 1.069; HF ratio 1.066. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v10→v11** (round-43 v10 JPEG evidence, task-222 sources q91/q83 vs round-44 v11,
  task-225 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.2823% avg, hair edge ratio
  0.974, HF ratio 0.985, hair mean abs diff 3.15/255 (range 2.25–4.31);
  background mean abs diff 0.48/255; background edge/HF ratios
  2.036/1.677 avg (background edge ratio inflated because the v10 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v11**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,437 pixels/frame blurred; 557,044 far/near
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
  5,082,845); mean added 0.82/255, maximum added 42.6/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-42/41 shadow +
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

## 6. Round-44 changes, escape-strand evidence, diagnostics, and reproduce

- **Escape-strand geometry layer (task-225, source-only; no new controls/schema/presets;
  guide topology/60 strips/stubble/wisps/shadows unchanged)**: ~1,200–1,800 loose
  mid-guide-anchored strands (t≈0.3–0.98 on guide arcs; 15–45 mm; radius 0.04–0.11 mm;
  3–6 segments; curl/bend/gravity; swept along/away from guide/tangent + outward; lighter
  pigment/exposure; tapered tip; anchored at guide guide-node t (linear index interpolation, not arc length) and following the CURRENT solved
  guide point — two-pose/moved-guide test proves it follows the guide point, not the
  root; deterministic static seed; strict mask: no face/ear/neck/eye/nostril poking;
  bounded budget). Exact counts/budget and the generator's quick A/B are in
  `docs/hair-ribbons.md` Round-44 section. **Measured v10→v11 here** (39 macro/back/detail
  frames): hair-mask coverage 28.1034%→28.4419% (+1.2%, +0.34
  pp), hair mean luma +0.4%, hair edge/HF 1.005/1.005, 8×8 LC 1.002;
  composite mean luma +0.23%, edge 1.036, HF 1.035;
  macro coverage 40.59→41.0313% (edge 1.005, HF
  1.006), back 10.9502→11.08% (edge 1.001,
  HF 1.000), detail 21.5319→21.884% (edge
  1.008, HF 1.006); focus rows in §4. **Small changes; sparse
  thin ribbon strips, not full fibres; strand detail still Partial; NOT fixed.**
- **New `escape_diagnostics`**: 39 keys (19 macro + 10 back + 10 detail), 16 focus keys;
  hair-mask coverage/luma/edge/HF/LC before (v10 snapshot) → after; composite
  before/after (after from shipped frames/ for all 39; before from shipped v10/ for 19
  keys and from a capture-time round-43 v10 worktree render for the 20 macro-braid/
  macro-end/detail keys — same commit d389a8ddc, same q91/q83, decoded-JPEG numbers;
  JPEGs not shipped, budget; `side_render_before_keys` + `before_source`). Independent
  recompute guards: composite mean luma from shipped frames/ (all 39 after) and v10/
  (19 shipped before) via sips→BMP; full composite edge/HF recompute on chignon-back
  before+after and braid-macro-braid after; coverage arithmetic vs snapshot/frames; hair
  stats matched to frame/snapshot `studio`.
- **Existing diagnostics re-baselined**: `wisp_diagnostics` (6 hairline wisp-band ROIs;
  before decoded v10 `v10/`, after v11; 6-ROI sips→BMP recompute); `strand_density` 19
  macro frames (before = `v10/frame_stats.json` snapshot; composite luma recompute 9
  keys); `scalp_coverage` 12 ROIs (v10→v11; hairline keys + chignon-crown allow ≤+2%
  non-material; secondary ≤+6%; others strict lower; hairline/lower totals); `dark_stroke`
  (v10→v11; `<0.10` 935→935, +0.0%; longest run 6→6 px;
  verdict "remains gone/stable").
- **`v10/` + `v10-v11-sheet.jpg`**: 30 round-43 v10 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v10/frame_stats.json` (69-frame v10 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged. `v9/` removed.
- **Frozen hashes**: hair_scalp.rs **5829d32e…**, hair_ribbons.rs **c9bad6f8…**,
  hair_generator_tests.rs **1e5b4b06…**, hair_ribbon_lod.rs 8d68c95d… (unchanged),
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…, female_material.wgsl
  FEMALEMAT, hair_generator.rs 18f30811…, hair_ribbons.wgsl c5c71dec…, female_hair.rs
  47d379c4…; lookdev sources (hair_lookdev.rs, camera.rs, metrics.rs, sheet.rs, post.rs,
  args.rs, provenance.rs, refs.rs), tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 153 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **3ad16cd2……** at final refresh
  (includes the task-225 Round-44 section + the round-44 v11 addendum). **Task-225 final gallery**: 46 presets rest+relaxed, validation PASS, determinism 0
  mismatches, 0 flags, 35.7 MiB compact 960×540, binary 96be4546…; **minima
  0.2316/0.2501/0.2316, floors 0.22/0.22/0.21 unchanged, margins
  +0.0116/+0.0301/+0.0216** (all pass; variant margin tight but ≥0.02 required); full
  lib 336 passed, ribbons 25/25 (new escape contract incl. moved-guide via
  HairSystemCheckpoint), catalogue geometry PASSED (long-hair 12,150 rows / 1,500
  escape; short-guide e.g. curly-pixie 10,650 / 0 escape; range 10,600–13,100), Python
  gallery 41 OK / presets 14 OK; tool render_hair_gallery.py 75ab5c27…; see
  `docs/hair-ribbons.md` Round-44 section.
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
  # full run; escape composite before for the 20 macro-braid/macro-end/detail keys comes
  # from a round-43 v10 worktree render (same commit, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v10-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
