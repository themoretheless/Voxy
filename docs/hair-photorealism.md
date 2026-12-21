# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 42, task-219/220; look-dev v9): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 42 (v9) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-219** sources:
**60 ribbon strips per guide (was 48; all 60 followers/guide sampled at Full), each strip
thinner (~0.848× width; total strip width 1.06× old so parting/crown coverage stays
comparable; footprint/alpha/exposure formulas unchanged, shadow slightly strengthened), LOD strips redesigned 60/30/15/5/3 with nested slot
sets + `root_strip()` (8 strips/guide at levels ≥8)**, and the shadow mix slightly
strengthened to offset the thinner-strip coverage change (part 0.78→0.84, front
0.52→0.56, temple 0.48→0.52, cap 0.72→0.76; masks/targets unchanged; face/forehead
untouched). Hair guide topology, curves, follower, WGSL, stubble/baby-hair/root-shadow
masks are unchanged from round 41; the round-41 task-216 hairline/seam/stubble fix and
round-39/40 task-213/210 body-skin UV/eye-branch dark-zigzag fix are retained. Round 42
**adds `strand_density` diagnostics** (19 macro frames: hair-mask coverage %, hair-mask
luma/edge/HF/local contrast; whole-frame composite luma/edge/HF from decoded JPEGs for
the 9 macro keys with v8 before-frames) and re-baselines the existing **`scalp_coverage`
(12 fixed ROIs) and `dark_stroke` v8→v9 non-regression**. **Strand-density outcome
(v8→v9): hair-mask coverage 40.2045%→40.4315% (+0.6%), hair
mean luma +0.6%; hair-mask edge/HF ratios 0.998/0.996 (flat
to slightly lower), 8×8 local contrast ratio 0.985; composite luma
+0.10%, edge ratio 1.000, HF ratio 0.999. The
generator reports a modest/subtle visual increase in fine longitudinal striations (their
Laplacian +0.4–1.4% on chignon/curly/soft-waves, braid flat); our global hair-mask
edge/HF do not measure an increase. Strand detail stays **Partial — modest/subtle
improvement, still ribbon strips / bundled rope; NOT fixed; 0/8.** **Hairline/parting/
crown (v8→v9 non-regression):** chignon-macro-part 31.31%→27.24% (13.0%),
braid-macro-part 36.47%→32.73% (10.3%), chignon-crown 17.2%; lower-front
bands chignon-lower 13.1%, braid-lower 5.4% (lower totals 9.2%); crown
11.7%; hairline-macro ROI 0.5% (essentially unchanged, did NOT materially
drop); residual pink at the lower front hairline; baby-hair wisps subtle; crown
reduced-not-fixed. **Dark stroke still gone** (v8→v9 primary `<0.10` 1156→1075,
−7.0% vs v8; longest dark run 6→6 px; v5 pre-fix 8,085 history).
The plan remains to stop calling this work "photoreal" — historical names are kept for
continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v9 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-41 v8 before-frames in `v8/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v8/frame_stats.json` (v8 hair-mask snapshot); `v8-v9-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `strand_density`,
`scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **38.51 MiB**, 44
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

Round-42 presentation layers, all image-space and all **not** evidence of realism:

- **v9 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-42 strand-density change (task-219; source-only; no new controls/schema/
  presets; guide topology unchanged; 462 default guides)**: (1) `STRIPS` 48→**60**; all
  60 followers/guide sampled at Full (`follower=(slot+guide)%60`); width factor
  `FOLLOWERS/strips` 1.25→1.0 × `STRAND_WIDTH=1.06` → **each strip 0.848× the old
  width** (target 0.84–0.88), total strip width 1.06× old (60·1.06 vs 48·1.25 = 60);
  (2) `hair_ribbon_lod.rs`: LOD strips 60/30/15/5/3 with explicit nested slot sets
  (Full 0..59; Portrait even; Figure ×4; Distant ×12; Tiny {0,24,48}), root sampling
  exactly 8 strips/guide for Full/Portrait/Figure via `root_strip()`, all 5 Distant strips (gain 8/5) and all 3 Tiny strips (gain 8/3); (3)
  `hair_ribbons/emit.rs` 60-strip emission; (4) `female_material.wgsl` shadow mix
  part 0.78→0.84, front 0.52→0.56, temple 0.48→0.52, cap 0.72→0.76 (masks/targets
  unchanged; face/forehead untouched); density contact cap 20/96 unchanged. Budget:
  ribbon verts **2,273,040** (462×4,920; +25.0%) + stubble 61,800 = **2,334,840**
  (+24.2%); ribbon indices 6,652,800 + 133,200 = **6,786,000** (+24.4%); per guide
  4,920 verts / 4,800 tris; runtime ~unchanged (13.7→13.8 s 1-view quick; 30-frame
  39.3 s). **Measured here** (`strand_density`, 19 macro frames; before = v8 snapshot
  `v8/frame_stats.json` + decoded `v8/` JPEG, after = v9): hair-mask coverage mean
  **40.2045%→40.4315%** (+0.6% relative, +0.23
  pp); per view: macro-braid 36.2323%→36.3506%; macro-end
  37.0234%→37.3856%; macro-part 56.8751%→57.154%; macro-crown
  20.0563%→20.1745%; macro-hairline 36.559%→36.6995%;
  hair-mask mean luma +0.6%; hair edge-energy ratio **0.998**,
  HF ratio **0.996**, 8×8 local-contrast ratio 0.985; composite
  whole-frame (9 keys): luma +0.10%, edge ratio
  1.000, HF ratio 0.999. So the 60-strip change keeps
  coverage/luma in the same range and does **not** measurably raise our global hair-mask
  edge/HF; the generator's own A/B reports a modest/subtle increase in fine longitudinal
  striations (Laplacian +0.4–1.4% on chignon/curly/soft-waves; braid flat) and the
  macro frames show more, finer strip edges. **Strand detail: modest/subtle improvement,
  still Partial — ribbon strips, not true fibres; braid still a bundled rope; NOT
  fixed.** Higher edge/HF is not a quality score; no strand count is claimed (coverage
  is a pixel-mask proxy only).
- **Round-41 hairline/parting fix (task-216; retained)**: (a) whorl cluster-size bias
  fixed (`near_whorl=1−smooth01((d−35mm)/30mm)`; near-whorl clusters actually 2–3
  stubs; overall main sizes 1/2/3 = 606/2,922/4,472); (b) STUB_TARGET 7,000→**8,000**
  (range 7,600–8,500), seam weight 1.4→**1.8** (~3,060 seam stubs), lower-front/temple
  priority +1.0→**+2.4**; (c) **700 dedicated baby-hair wisps** (separate R2 sampling in
  hairline/temple band; clusters 1–2 = 212/488; length 3.1–8.0 mm, radius 0.07–0.20 mm,
  2–4 segments, bend 0.30–0.75, swept down/outward, lighter pigment ×0.72, exposure
  0.50–0.82; hairline/temple band only, no face/ear/sideburn/neck; same stubble mesh);
  (d) scalp root-shadow extension (centre-part band |x| 30→45 mm + deeper; soft
  lower-front hairline rim max 0.52; temple bands 0.48; crown/cap unchanged; neutral
  target (0.29, 0.245, 0.205) at 0.92·shadow; face/forehead below hairline, eyes/brows
  untouched). Total 8,700 stubs = main 8,000 + baby 700; stubble verts 61,800 =
  3.29% of 1,880,232 (round 41). **Measured v8→v9 (this lookdev's own 12 fixed ROIs;
  non-regression)**: crown macros 4098→3620 px (**11.7% lower**),
  2.2296%→1.9695%, mean luma 0.355→0.356; **parting**
  chignon-macro-part 21419→18631 (**13.0%**), bright-pink 31.31%→27.24%,
  mean luma 0.439→0.437; braid-macro-part 23560→21144 (**10.3%**),
  36.47%→32.73%, mean luma 0.4381→0.438; chignon-crown 11063→9159
  (17.2%); **front-hairline/lower-part bands** chignon-lower 10737→9328
  (13.1%), braid-lower 11149→10552 (5.4%), lower totals
  21886→19880 (**9.2%**; smaller than round 41's 33.5% drop because round 42
  is a non-regression check with shadow tuning + thinner strips); **hairline macros**
  298879→297496 (**0.5% — essentially unchanged; did NOT materially drop**;
  chignon +0.2%, high-ponytail +0.7%; forehead-dominated ROI + localised/soft shadow);
  soft-waves 8.3%, wolf-cut 0.9%, curly 21.7%; primary-9 380905→369930
  (2.9%); all-12 418118→403824 (3.4%). **Residuals**: lower-front
  hairline still pinkish; baby-hair wisps subtle; hairline silhouette fairly circular;
  crown reduced-not-fixed; 0/8.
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
  round-40 v6→v7: 968→1,035 (+6.9%), longest run 5→7 px, no new band; round-41
  v7→v8: 1,035→1,156 (+11.7%), longest run 7→6 px, no new band. **Round-42 v8→v9
  non-regression** (v8 = post-task-216 fixed baseline; thinner strips change
  per-strip dark px): primary `<0.10` **1156→1075 (−7.0% vs v8; far below
  the v5 pre-fix 8,085)**, `<0.12` 2379→2177, `<0.20` 8760→7715,
  mean luma 0.4418→0.4404; chignon-macro-part 928→887,
  braid-macro-part 177→133, chignon-crown 51→55. Longest
  continuous `<0.10` horizontal dark run (a band/rope would be long; stubble dashes
  short): **6→6 px** — no new black band; the dark zigzag remains
  gone; no −100% claim.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-38
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-39 body-UV/eye-branch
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
  rules as above; task-219 changes the strip count/width (60 strips, thinner).
- **v8-before and v8-v9 sheet are NOT a post A/B**: post parameters are identical in
  v8 and v9; **both are q91 base / q83 macro** (same JPEG quality settings), so `v8/`
  vs v9 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.8417%, hair edge ratio 0.966, HF ratio 0.979, hair mean abs diff
  7.41/255 (range 5.89–12.66); background mean abs diff 0.49/255,
  background edge/HF ratios 1.912/1.605 avg. **Background caveat**: the v8
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v8 frames, originally
  captured in round 41 with round-40 v7 sources + the new macro-hairline camera —
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-42 source changes are the task-219 60-strip/thinner-ribbon/LOD change and the
small shadow-mix compensation; post is unchanged from round 36.

## 2. Acceptance rubric — current status (round 42, after task-219 60-strip/thinner-ribbon change)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-42 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest/subtle improvement, still not met** | Task-219 raises gathered/braid strips **48→60** (all 60 followers/guide sampled at Full; each strip 0.848× width, total strip width 1.06× old; LOD 60/30/15/5/3 with nested slots; 462 guides → 2,273,040 ribbon verts + 61,800 stubble = 2,334,840, +24.2%; runtime ~unchanged). **Measured (strand_density, 19 macro frames):** hair-mask coverage 40.2045%→40.4315% (+0.6%; per view: macro-braid 36.2323→36.3506%, macro-end 37.0234→37.3856%, macro-part 56.8751→57.154%, macro-crown 20.0563→20.1745%, macro-hairline 36.559→36.6995%); hair mean luma +0.6%; hair edge-energy ratio **0.998**, HF ratio **0.996**, 8×8 local-contrast ratio 0.985; composite luma +0.10%, edge 1.000, HF 0.999. So our global hair-mask edge/HF do **not** measurably rise; the generator's Laplacian reports a modest +0.4–1.4% on chignon/curly/soft-waves (braid flat) and the macro braid/curly/chignon frames show **more fine longitudinal striations** — a **subtle** visual change, not dramatic. Still: the 60 strips are **flat ribbon strips**, not individual fibres; the braid still reads as a **bundled rope**; gaps are painted; no per-fibre silhouette, split ends or fibre-level taper; the earlier 6-sub-fibre change remains subtle (v4→v5 MAD 0.97/255, 4.1% px >8); `soft-waves-macro-braid` shows broad parallel stripes, `wolf-cut-macro-braid` stacked ribbon ends and criss-cross strips. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); hairline/parting pink reduced vs v8, baby-hair wisps present but subtle; crown/parting reduced NOT fixed; still not met** | **Dark zigzag** (pre-existing "dark crossing ribbon stroke"): proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 42 keeps it gone: v8→v9 1156→1075 (+7.0%), longest continuous dark run 6→6 px, no new black band; `<0.20` 8760→7715 (denser stubble + thinner strips add legitimate dark px). **Hairline/parting/crown (v8→v9 non-regression, task-216 fix retained; task-219 thinner strips + shadow tuning):** **crown** 4098→3620 (11.7%), 2.2296%→1.9695%; **parting** chignon-macro-part bright-pink 31.31%→27.24% (13.0%), braid-macro-part 36.47%→32.73% (10.3%), chignon-crown 17.2%; **front-hairline/lower-part bands** chignon-lower 37.28%→32.39% (13.1%), braid-lower 41.91%→39.67% (5.4%), lower totals 9.2%; **hairline macros** 298879→297496 (0.5% — **essentially unchanged; did NOT materially drop**; forehead-dominated ROI + localised/soft shadow; chignon +0.2%, high-ponytail +0.7%). Baby-hair wisps (task-216: 700 fine 3–8 mm curly hairs at the hairline/temple, 2 new `macro-hairline` views at ~0.35 m) are **present but subtle**; the lower front hairline is **still pinkish**, the hairline silhouette is still fairly circular, scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes read as a smooth mass; flyaway count/curvature range is small. Task-219 adds more/thinner strips (60/guide) — slightly more strip edges in the mass, not more free-flying fibres; silhouette/flyaway status materially unchanged. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-40/41 add a localised **scalp root-shadow colour blend** (crown/whorl + extended hairline/temple + lower centre-part; round-42 slightly strengthens it: part 0.84, front 0.56, temple 0.52, cap 0.76 — a skin-colour blend, not a light-transport model; no cast shadows from the denser stubble or baby hairs). Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-37 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-216); round-42 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our v8→v9 non-hair closeup *background* MAD 0.4761/0.4644 (the flat-grey background mask excludes the face), hair-mask closeup MAD 6.57/5.89 (thinner ribbons), central-face box MAD chignon 0.066 / braid 0.040 → face/eyes interior unchanged; see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | 2 `macro-hairline` + 15 macro + 2 crown macros (24 deg, 0.27–0.72 m; hairline ~0.35 m) + round-36 depth-CoC DOF (all 69 frames, 0 hair px blurred; mean 1,491,984 px/frame; 567,049 far/near non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 0–149 px; crown macro 201,399 non-hair subject px; hairline macro foreground face in focus 0 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform; 5 DOF keys/10 maps. Round-42 strand change does not touch post/lighting. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 42 raises ribbon strips to 60 and thins
them: our `strand_density` shows hair-mask coverage 40.2045%→40.4315%
(+0.6%), hair mean luma +0.6%, hair edge/HF ratios
0.998/0.996 (flat to slightly lower), composite ~1.000; the generator
reports a modest/subtle visual increase in fine longitudinal striations. **Strand
detail remains Partial — modest/subtle improvement, still flat ribbon strips / bundled
rope; not fixed.** Hairline/parting/crown (v8→v9 non-regression, task-216 fix retained,
task-219 thinner strips + shadow tuning): **crown** 4098→3620 (11.7%),
2.2296%→1.9695%; **parting** chignon-macro-part 31.31%→27.24%
(13.0%), braid-macro-part 36.47%→32.73% (10.3%), chignon-crown 17.2%;
**front-hairline/lower-part bands** chignon-lower 13.1%, braid-lower 5.4%,
lower totals 9.2%; **hairline macros** 298879→297496 (0.5% —
essentially unchanged, did NOT materially drop); baby-hair wisps are **present but
subtle**; lower front hairline **still pinkish**; hairline silhouette still fairly
circular. **Crown patch stays reduced, not fixed.** **The dark zigzag remains gone** —
it was a body skin UV/atlas + eye-branch artifact (NOT hair); v8→v9 primary `<0.10`
1156→1075 (+7.0%; far below the v5 pre-fix 8,085), longest continuous dark
run 6→6 px (no new black band), `<0.20` 8760→7715.
**Flyaways** remain subtle (MAD 0.93/255, 1.49% px >8; long straight criss-cross
strips unchanged); **tips** fade into finer wisps but recede visible ends
(−8.7%/−5.8% coverage; ~7% frame height) and still read pale at grazing angles;
**head/skin/eyes** not met (generated eyes active; pore/microheight/roughness atlas
data verified reaching the body shader; mannequin skin/scalp/temple exposed by macros;
scalp shadow is a colour blend, not follicles); shadow/translucency approximate;
colour partial; composition/lighting partial; **reference match not met** (8 boards,
uncalibrated, no perceptual score). The verdict is unchanged: **stylised look-dev on a
synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 42. Each board has the
v9 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v9: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v9: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v9: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v9: bright-pink 31.31%→27.24%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v9 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v9 A/B (`ab_flat`), v8→v9 source-change (`v8_vs_v9`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `strand_density`, `dark_stroke`
and `scalp_coverage` ROI diagnostics, reference records and bloom/halation stats are
included.

- **Strand-density / coverage diagnostics (`strand_density`, new round 42; 19 macro
  frames)**. `hair_coverage_pct` = hair-mask pixels / (1920×1080) × 100 (hair-only
  render vs flat clear colour; a coverage proxy, **NOT a strand count**). `hair` =
  raw-render hair-mask region stats: Rec.709 mean luma, edge energy = mean |Δluma| over
  right/down neighbours, HF energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before =
  `v8/frame_stats.json` snapshot (hair_pixels + raw hair-mask stats copied from the
  committed round-41 metrics); after = v9 hair-mask counts + raw-render stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on the decoded
  JPEGs (before `v8/<key>.jpg`, after `frames/<key>.jpg`) for the 9 macro keys whose v8
  before-frames are kept (5 macro-part + 2 crown + 2 hairline); includes backdrop/face,
  descriptive only, not a quality score. **Totals: hair-mask coverage mean
  40.2045%→40.4315% (+0.6% relative, +0.23 pp);
  hair mean luma +0.6%; hair edge-energy ratio 0.998; HF ratio
  0.996; 8×8 local-contrast ratio 0.985; composite (9
  keys): luma +0.10%, edge ratio 1.000, HF ratio
  0.999.** Per-view coverage: macro-braid 36.2323→36.3506%,
  macro-end 37.0234→37.3856%, macro-part 56.8751→57.154%,
  macro-crown 20.0563→20.1745%, macro-hairline 36.559→36.6995%.
  **Honest read**: coverage/luma essentially unchanged; our global hair-mask edge/HF
  flat-to-slightly-lower (finer strip boundaries do not raise the mean gradient; grain
  and overlap also affect it); composite ~1.000. The generator's Laplacian reports
  modest increases (+0.4–1.4% on chignon/curly/soft-waves; braid flat). More distinct
  fine strip edges are visible in the macro close-ups (subtle, not dramatic); still
  ribbon strips, still a bundled braid; a higher edge/HF number would not be a quality
  score. **Strand detail: partial, modest/subtle improvement, not fixed.**
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed
  ROIs; v8→v9 non-regression)**: before = decoded round-41 v8 JPEG in `v8/`, after =
  decoded round-42 v9 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed
  raw/JPEG domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 &
  G−B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance
  + low blue ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage proxy,
  not real follicle coverage). This lookdev block uses its own documented ROIs/classes,
  independent of the generator's quick ROIs/mask. The 2 hairline before-frames are v8
  frames (originally captured in round 41 with round-40 v7 sources + the new
  macro-hairline camera; camera-only addition, same post/lighting). **Round-42 context**:
  no new stubble/shadow/baby-hair change; 60 strips/guide + thinner strips + opacity/
  exposure tuning + slightly stronger shadow mix (part 0.84, front 0.56, temple 0.52,
  cap 0.76), so this is a non-regression check (pink should not rise; ideally improves
  via denser coverage).

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v8→v9 | bright-pink % v8→v9 | mean luma v8→v9 | dark hair/stubble % v8→v9 | cover % v8→v9 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 1433→1138 | 1.53→1.22 | 0.3943→0.3956 | 22.09→21.5 | 98.47→98.78 | +20.6% |
| bubble-ponytail-macro-crown | yes | 90200 | 2665→2482 | 2.95→2.75 | 0.3156→0.3164 | 52.42→52.08 | 97.05→97.25 | +6.9% |
| chignon-macro-part | yes | 68400 | 21419→18631 | 31.31→27.24 | 0.439→0.437 | 16.2→16.14 | 68.69→72.76 | +13.0% |
| braid-macro-part | yes | 64600 | 23560→21144 | 36.47→32.73 | 0.4381→0.438 | 10.98→9.57 | 63.53→67.27000000000001 | +10.3% |
| chignon-crown | yes | 28600 | 11063→9159 | 38.68→32.02 | 0.4571→0.4538 | 11.29→11.13 | 61.32→67.97999999999999 | +17.2% |
| soft-waves-macro-part | no | 78376 | 9099→8344 | 11.61→10.65 | 0.2998→0.2981 | 52.31→52.17 | 88.39→89.35 | +8.3% |
| wolf-cut-macro-part | no | 78376 | 16950→16804 | 21.63→21.44 | 0.339→0.3392 | 30.8→29.65 | 78.37→78.56 | +0.9% |
| curly-macro-part | no | 78376 | 11164→8746 | 14.24→11.16 | 0.3363→0.3324 | 46.83→47.08 | 85.76→88.84 | +21.7% |
| chignon-macro-hairline | yes | 238000 | 137485→137273 | 57.77→57.68 | 0.4678→0.4665 | 22.66→22.67 | 42.23→42.32 | +0.2% |
| high-ponytail-macro-hairline | yes | 289000 | 161394→160223 | 55.85→55.44 | 0.4519→0.451 | 23.44→23.35 | 44.15→44.56 | +0.7% |
| chignon-macro-part-lower | yes | 28800 | 10737→9328 | 37.28→32.39 | 0.43→0.4278 | 17.82→17.59 | 62.72→67.61 | +13.1% |
| braid-macro-part-lower | yes | 26600 | 11149→10552 | 41.91→39.67 | 0.4459→0.4454 | 9.97→8.45 | 58.09→60.33 | +5.4% |

  **Crown-macro totals (2 keys)**: bright-pink 4098→3620 (11.7%
  lower); bright-pink 2.2296%→1.9695%; broad bright-skin
  10.7176%→10.117% (5.6%); mean luma 0.355→0.356;
  dark hair/stubble 36.9782%→36.5049%; cover 97.7704%→98.0305%.
  **Hairline macros (2 keys)**: bright-pink 298879→297496 (**0.5% lower —
  essentially unchanged; did NOT materially drop**; chignon +0.2%, high-ponytail +0.7%;
  forehead-dominated ROI + localised/soft shadow); bright-pink 56.7133%→56.4509%;
  broad bright-skin 2.2% lower; mean luma 0.4599→0.4588; dark
  hair/stubble 23.088%→23.0406%; cover 43.2867%→43.5491%.
  **Front-hairline/lower-part bands (2 keys)**: 21886→19880 (**9.2% lower**);
  39.5054%→35.8845%; mean luma 0.438→0.4366; chignon-lower
  10737→9328 (13.1%), braid-lower 11149→10552 (5.4%).
  **Primary 9 keys**: 380905→369930 (2.9%), mean luma 0.4266→0.4257.
  **All 12 ROIs**: 418118→403824 (3.4%).
  Per-key: chignon-macro-part 21419→18631 (13.0%; 31.31%→27.24%, mean
  luma 0.439→0.437), braid-macro-part 23560→21144 (10.3%;
  36.47%→32.73%, mean luma 0.4381→0.438), chignon-crown 11063→9159
  (17.2%); soft-waves 8.3%, wolf-cut 0.9%, curly 21.7%.
  **Verdict**: crown-macro bright-pink px 4098->3620 (11.7% lower); hairline-macro bright-pink 298879->297496 (0.5% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 56.7%->56.5% of ROI, mean luma 0.4599->0.4588, dark hair/stubble 23.1%->23.0%); front-hairline/lower-part: chignon-lower 37.3%->32.4% (+13.1%), braid-lower 41.9%->39.7% (+5.4%); parting/crown-view: chignon-macro-part 31.3%->27.2% (+13.0%), braid-macro-part 36.5%->32.7% (+10.3%), chignon-crown 38.7%->32.0% (+17.2%); all 12 ROIs 418118->403824 (+3.4%).
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. **Hairline/parting:
  reduced, not fixed** (lower-front/parting pink reduced vs v8; hairline-macro ROI
  essentially unchanged; lower front hairline still pinkish; baby-hair wisps subtle);
  **crown patch: reduced, not fixed**.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v8→v9 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v8 JPEG in `v8/`, after = decoded v9 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v8→v9 | `<0.12` v8→v9 | `<0.20` v8→v9 | mean luma v8→v9 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 928→887 | 1725→1651 | 5066→4783 | 0.439→0.437 | 6→6 |
| braid-macro-part | yes | 177→133 | 459→334 | 2571→1887 | 0.4381→0.438 | 2→3 |
| chignon-crown | yes | 51→55 | 195→192 | 1123→1045 | 0.4571→0.4538 | 4→4 |
| soft-waves-macro-part | no | 58→46 | 181→151 | 11661→11328 | 0.2998→0.2981 | 2→2 |
| wolf-cut-macro-part | no | 18→25 | 55→59 | 1562→1429 | 0.339→0.3392 | 2→2 |
| curly-macro-part | no | 180→152 | 561→452 | 14865→14669 | 0.3363→0.3324 | 2→3 |

  **Primary totals**: `<0.10` 1156→1075 (−7.0% vs v8; the v8 post-fix
  baseline is already far below the v5 pre-fix 8,085), `<0.12` 2379→2177,
  `<0.20` 8760→7715, mean luma 0.4418→0.4404. Longest continuous
  `<0.10` horizontal dark run 6→6 px — a continuous band/rope
  would produce long runs; short runs mean the remaining dark px are stubble dashes /
  rootlet pixels; **no new black band**. **Verdict**: dark-stroke remains gone/stable after the task-219 60-strips/guide thinner-ribbon change: v8->v9 primary-ROI dark<0.10 px 1156->1075 (-7.0% vs v8; v8 is already the post-task-216 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 8760->7715; mean luma 0.4418->0.4404
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, longest run 7→6 px; v8→v9 above. Cause/fix in §1
  (body skin UV/atlas + eye branch, NOT hair).
- **Hair-mask v9 studio** over the 69 frames: mean luma 0.183–0.441
  (aggregate 0.278); edge energy 0.0293–0.0743 (aggregate 0.0455);
  high-frequency energy 0.0212–0.0510 (aggregate 0.0318); 8×8 local contrast
  0.0355–0.0737 (aggregate 0.0502). Macro+crown+hairline subset (19
  frames): mean luma 0.2650; edge 0.0481; HF 0.0330; hair pixels mean 838,388.
  Crown macro (2): mean luma 0.2843; edge 0.0645; hair px mean 418,338.
- **A/B flat→v9** over the 20 flat pairs: mean hair-mask luma shift +0.51%
  (aggregate); edge-energy ratio 1.066; HF ratio 1.063. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v8→v9** (round-41 v8 JPEG evidence, task-216 sources q91/q83 vs round-42 v9,
  task-219 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.8417% avg, hair edge ratio
  0.966, HF ratio 0.979, hair mean abs diff 7.41/255 (range 5.89–12.66);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.912/1.605 avg (background edge ratio inflated because the v8 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v9**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,491,984 pixels/frame blurred; 567,049 far/near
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
  5,081,459); mean added 0.82/255, maximum added 42.6/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-40/41 shadow +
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

## 6. Round-42 changes, strand-density evidence, diagnostics, and reproduce

- **Strand-density change (task-219, source-only; no new controls/schema/presets; guide
  topology unchanged)**: `STRIPS` 48→60 (all 60 followers/guide at Full; each strip
  0.848× width; total strip width 1.06× old); `hair_ribbon_lod.rs` LOD strips
  60/30/15/5/3 with nested slot sets and `root_strip()`; `hair_ribbons/emit.rs`
  60-strip emission; `female_material.wgsl` shadow mix part 0.78→0.84, front
  0.52→0.56, temple 0.48→0.52, cap 0.72→0.76 (masks/targets unchanged; face/forehead
  untouched); density contact cap 20/96 unchanged. Budget: 462 default guides → ribbon
  verts 2,273,040 (462×4,920; +25.0%) + stubble 61,800 = 2,334,840 total (+24.2%);
  indices 6,652,800 + 133,200 = 6,786,000 (+24.4%); per guide 4,920 verts / 4,800 tris;
  runtime ~unchanged. Exact source change/number in `docs/hair-ribbons.md` Round-42
  section.
- **New `strand_density` diagnostics**: 19 macro frames; hair-mask coverage % (before =
  v8 snapshot `v8/frame_stats.json`, after = v9 counts), hair-mask luma/edge/HF/local
  contrast (raw render, both sides), composite whole-frame luma/edge/HF from decoded
  JPEGs (9 keys: 5 macro-part + 2 crown + 2 hairline). Independent recompute guards: all
  10 composite keys' mean luma recomputed from shipped v8/ + frames/ JPEGs via sips→BMP;
  composite edge/HF recomputed on chignon-macro-part before+after; coverage arithmetic
  verified against hair_pixels; hair stats matched to frame/snapshot `studio` stats.
- **Existing diagnostics re-baselined**: `scalp_coverage` 12 ROIs (v8→v9; guard relaxed
  for hairline keys: non-material change allowed, verdict must state "did NOT materially
  drop"; lower-band guard >=5% non-regression; dark non-regression ≤1.25× v8 + band
  metric); `dark_stroke` (v8→v9; `<0.10` 1156→1075, +7.0%, longest run
  6→6 px; verdict "remains gone/stable").
- **`v8/` + `v8-v9-sheet.jpg`**: 30 round-41 v8 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v8/frame_stats.json` (69-frame v8 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged. `v7/` removed.
- **Frozen hashes**: hair_ribbons.rs **f70bcc1b…**, hair_ribbon_lod.rs
  **c6392e6b…**, hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl **e7e3feba…**, hair_scalp.rs 9d326920… (unchanged
  round-41), hair_generator.rs 18f30811…, hair_ribbons.wgsl c5c71dec…, female_hair.rs
  47d379c4…, hair_generator_tests.rs f7495c19…; lookdev sources (hair_lookdev.rs,
  camera.rs, metrics.rs, sheet.rs, post.rs, args.rs, provenance.rs, refs.rs),
  tools/render_hair_lookdev.py, tools/test_hair_lookdev.py and all 44 sources /
  153 outputs hashed in `provenance.json`. `docs/hair-ribbons.md`
  **{27b2875411f8330f…}…** at final refresh (includes the task-219 Round-42 section + the
  round-42 v9 addendum). **Task-219 final gallery**: 46 presets rest+relaxed rebuilt on
  the final tree, validation PASS, determinism 0 mismatches within documented
  tolerance, 0 flags, 35.3 MiB compact 960×540, binary 795bd2e3…; **minima
  0.2335/0.2551/0.2335, floors 0.22/0.22/0.21 (unchanged), margins
  +0.0135/+0.0351/+0.0235** (all ≥ required 0.01/0.01/0.02); full lib 333 passed,
  ribbons 22/22, catalogue geometry PASSED, Python gallery 41 OK / presets 14 OK;
  tool render_hair_gallery.py 6844bb94…; see `docs/hair-ribbons.md` Round-42 section
  (task-219's own evidence).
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
  python3 tools/render_hair_lookdev.py            # render + 8 reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
