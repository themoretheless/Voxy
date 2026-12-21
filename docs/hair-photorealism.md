# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 43, task-222/223; look-dev v10): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 43 (v10) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-222** sources: a new
**real-geometry long-wisp layer** of fine curved strands (**~1,800–2,800 wisps; 8–28 mm;
radius 0.045–0.13 mm; 3–6 segments; gentle curl/bend + gravity; lighter pigment/exposure;
tapered tip; anchored on front hairline/temple, parting seam and crown/whorl bands,
attached like stubble; no face/ear/neck**) integrated in the stubble/ribbon mesh + LOD/
partition/bounds, on top of the round-42 60-strip/guide thinner ribbons and the round-41
task-216 stubble/baby-hair/scalp-shadow layers (task-210 body-skin dark-zigzag fix
retained; guide topology/60 strips unchanged). Round 43 **adds `wisp_diagnostics`**
(v9→v10): 6 skin/hairline wisp-band proxy ROIs on the 2 hairline macros (forehead, temple,
hairline-crossing bands: bright-pink / broad skin / dark hair-stubble-wisp coverage +
wisp proxy = luma<0.40 px, connected components, longest run) + `hairline_roi_cov`
(hairline macros, macro-part, chignon-crown, crown macros), and re-baselines
`strand_density` (19 macro frames), `scalp_coverage` (12 ROIs) and `dark_stroke` to
v9→v10. **Measured (v9→v10): wisp-band proxy wisp<0.40 px 11650→13013
(+1363), coverage 3.4079%→3.8066% (+0.40 pp), components
485→686 (+201), dark<0.28 1.6419%→1.7572%,
bright-pink 96.4961%→96.1033%, mean luma 0.6088→0.6061;
hairline macros bright-pink 56.4509%→55.0374% (2.5%), dark hair/stubble/wisp
23.0406%→23.0871%; chignon-macro-part 27.24%→26.15% (4.0%),
braid-macro-part 32.73%→30.37% (7.2%), chignon-crown -1.2%; lower-front
bands chignon-lower 7.3%, braid-lower 7.8% (lower totals 7.6%); crown
10.5%.** **Long wisps are present as real geometry and visible as individual fine
curved strands crossing the hairline/parting/crown in the macros, but remain sparse
geometry strips — NOT a full fibre/baby-hair fringe; strand detail stays Partial; NOT
fixed; 0/8.** **Dark stroke still gone:** v9→v10 primary `<0.10` 1075→935
(+13.0% vs v9; longest dark run 6→6 px; v5 pre-fix 8,085 history).
The plan remains to stop calling this work "photoreal" — historical names are kept for
continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v10 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-42 v9 before-frames in `v9/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v9/frame_stats.json` (v9 hair-mask snapshot); `v9-v10-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `wisp_diagnostics`, `strand_density`,
`scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **38.73 MiB**, 44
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

- **v10 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
- **Round-43 long-wisp geometry layer (task-222; source-only; no new controls/schema/
  presets; guide topology/60 strips/stubble/shadows unchanged)**: a new deterministic
  wisp category (~1,800–2,800 wisps; hairline/temple band ~900–1,200, parting seam
  ~400–600, crown/whorl ~300–500) with **length 8–28 mm, radius 0.045–0.13 mm, 3–6
  segments, gentle curl/bend + gravity, swept down/outward/toward the part, lighter
  pigment/exposure, tapered tip**, anchored to the nearest guide root/scalp pose like
  stubble; static rest seed; no face/ear/neck; bounded budget. Exact source change,
  counts, budget and the generator's quick A/B are in `docs/hair-ribbons.md` Round-43
  section. **Measured here**: `wisp_diagnostics` wisp-band proxy (6 ROIs on the 2
  hairline macros; before decoded v9 `v9/`, after decoded v10 `frames/`): wisp<0.40 px
  **11650→13013 (+1363)**, coverage **3.4079%→3.8066%**
  (+0.40 pp), components **485→686 (+201)**,
  dark<0.28 1.6419%→1.7572%, bright-pink 96.4961%→96.1033%,
  mean luma 0.6088→0.6061 (pooled 6 ROIs); the per-ROI / per-group
  values and the hairline/macro-part/crown coverage are in §4. **The wisp-band proxy is a
  dark-mark coverage/component proxy, NOT a wisp count** (hair fringe, stubble and
  occlusion contribute); it shows whether dark marks on the forehead/temple/hairline
  bands increase. **Honest read**: the new long wisps are real geometry and visible as
  individual fine curved strands in the hairline/parting/crown macro close-ups (and the
  generator's quick A/B reports the expected hairline dark-coverage / pink changes), but
  they remain **sparse, strip-like geometry** — not a full feathered fringe; the lower
  front hairline is still pinkish, the hairline silhouette is still fairly circular, and
  the crown patch stays reduced-not-fixed. **Wisp/strand detail: modest, still Partial;
  NOT fixed; 0/8.**
- **Round-42 history (task-219; retained)**: 60 ribbon strips/guide (was 48; all 60
  followers sampled at Full; each 0.848× width; total strip width 1.06×; LOD 60/30/15/5/3
  with nested slots + `root_strip()`; ribbon verts 2,273,040 + 61,800 stubble = 2,334,840,
  +24.2%), shadow mix part 0.84 / front 0.56 / temple 0.52 / cap 0.76. Round-42 measured
  v8→v9: hair-mask coverage 40.20→40.43% (+0.56% rel), luma +0.6%, hair edge/HF 0.998/0.996
  (flat/slightly lower), composite ~1.000; the generator's Laplacian +0.4–1.4% on
  chignon/curly/soft-waves — a **modest/subtle** strand improvement, still flat ribbon
  strips and a bundled rope; 0/8.
- **Round-41/42 hairline/parting context (task-216; retained)**: whorl cluster-bias fix
  (near-whorl clusters 2–3 stubs), STUB_TARGET 8,000, seam 1.8, lower-front/temple +2.4,
  700 dedicated baby-hair wisps (3.1–8.0 mm, radius 0.07–0.20 mm), extended scalp root
  shadow (centre-part band |x| 45 mm + soft lower-front rim 0.52, temple 0.48). **Measured
  v9→v10 (this lookdev's own 12 fixed ROIs; non-regression)**: crown macros
  3620→3239 px (**10.5%**), 1.9695%→1.7622%, mean luma
  0.356→0.3519; **parting** chignon-macro-part 18631→17885
  (**4.0%**), bright-pink 27.24%→26.15%, mean luma 0.437→0.424;
  braid-macro-part 21144→19620 (**7.2%**), 32.73%→30.37%, mean luma
  0.438→0.4259; chignon-crown 9159→9265 (-1.2%); **front-hairline/
  lower-part bands** chignon-lower 9328→8643 (7.3%), braid-lower
  10552→9728 (7.8%), lower totals 19880→18371 (**7.6%**);
  **hairline macros** 297496→290047 (**2.5%**; 56.4509%→55.0374%)
  and dark hair/stubble/wisp 23.0406%→23.0871%; soft-waves 7.7%, wolf-cut
  0.3%, curly -5.3%; primary-9 369930→358427 (3.1%); all-12
  403824→392103 (2.9%). **Residuals**: lower-front hairline still pinkish;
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
  round-40 v6→v7: 968→1,035 (+6.9%), longest run 5→7 px; round-41 v7→v8: 1,035→1,156
  (+11.7%), run 7→6 px; round-42 v8→v9: 1,156→1,075 (−7.0%), run 6→6 px; no new band.
  **Round-43 v9→v10 non-regression** (v9 = post-task-219 fixed baseline; long wisps
  are thin light-exposed geometry that can add dark px): primary `<0.10`
  **1075→935 (+13.0% vs v9; far below the v5 pre-fix 8,085)**, `<0.12`
  2177→1980, `<0.20` 7715→7965, mean luma 0.4404→0.4283;
  chignon-macro-part 887→775, braid-macro-part 133→120,
  chignon-crown 55→40. Longest continuous `<0.10` horizontal dark run
  (a band/rope would be long; stubble/wisp dashes short): **6→6 px**
  — no new black band; the dark zigzag remains gone; no −100% claim.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-39
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-40 body-UV/eye-branch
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
  rules as above; task-222 changes the strip count/width (60 strips, thinner).
- **v9-before and v9-v10 sheet are NOT a post A/B**: post parameters are identical in
  v9 and v10; **both are q91 base / q83 macro** (same JPEG quality settings), so `v9/`
  vs v10 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.1254%, hair edge ratio 0.971, HF ratio 0.984, hair mean abs diff
  3.02/255 (range 2.32–3.79); background mean abs diff 0.48/255,
  background edge/HF ratios 1.955/1.616 avg. **Background caveat**: the v9
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v9 frames — originally
  captured in round 41 with round-40 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-222 long-wisp geometry layer; post is unchanged from
round 36 (round-42 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 43, after task-222 long-wisp geometry layer)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-43 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest improvement from 60 strips + sparse long wisps, still not met** | Round-42 60-strip/thinner-ribbon change retained (48→60 strips, 0.848× width, LOD 60/30/15/5/3; 2,273,040 ribbon verts + 61,800 stubble). **NEW round-43 task-222 long-wisp layer**: ~1,800–2,800 real-geometry fine curved strands (8–28 mm, radius 0.045–0.13 mm, 3–6 segments, gentle curl/bend + gravity, lighter pigment/exposure, tapered tip; anchored on hairline/temple, parting seam, crown/whorl; attached like stubble). **Measured (`wisp_diagnostics` wisp-band proxy, 6 ROIs; before v9/ after v10)**: wisp<0.40 px 11650→13013 (+1363), coverage 3.4079%→3.8066% (+0.40 pp), components 485→686 (+201), dark<0.28 1.6419%→1.7572%, mean luma 0.6088→0.6061. **`strand_density` (19 macro frames)**: hair-mask coverage 40.4315%→40.59% (+0.4%), hair mean luma -0.0%, hair edge/HF ratios 1.006/1.006, 8×8 LC 1.004; composite -0.24%/1.022/1.022. **The new wisps are visible as individual fine curved strands crossing the hairline in the hairline macros and in the parting/crown close-ups** (generator quick A/B reports hairline dark-coverage/pink changes); **but they remain sparse, strip-like geometry**: not a full feathered fringe/fibre layer; the 60 ribbon strips are still flat ribbons and the braid still reads as a **bundled rope**; painted gaps/highlights; no per-fibre silhouette/split ends/fibre-level taper; wisp-band proxy counts dark marks/components, not wisps. **Modest improvement; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; much denser wisp/fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); long wisps present but sparse; hairline/parting pink reduced vs v9, crown/parting reduced NOT fixed; still not met** | **Dark zigzag** (pre-existing "dark crossing ribbon stroke"): proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 43 keeps it gone: v9→v10 1075→935 (+13.0%), longest continuous dark run 6→6 px, `<0.20` 7715→7965; no new black band. **Hairline/parting/crown (v9→v10 non-regression, task-222 long wisps; task-216 fix retained):** **crown** 3620→3239 (10.5%), 1.9695%→1.7622%; **parting** chignon-macro-part bright-pink 27.24%→26.15% (4.0%), braid-macro-part 32.73%→30.37% (7.2%), chignon-crown -1.2%; **front-hairline/lower-part bands** chignon-lower 32.39%→30.01% (7.3%), braid-lower 39.67%→36.57% (7.8%), lower totals 7.6%; **hairline macros** 297496→290047 (2.5%; bright-pink 56.4509%→55.0374%), dark hair/stubble/wisp 23.0406%→23.0871%; **wisp-band proxy** (6 forehead/temple/hairline-crossing ROIs): wisp<0.40 px 11650→13013 (+1363), components 485→686 (+201), dark<0.28 1.6419%→1.7572% — more dark marks on the hairline/skin bands; baby-hair wisps (700) + long wisps (1,800–2,800) are **present but sparse/strip-like**; the lower front hairline is **still pinkish**, hairline silhouette still fairly circular, scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes read as a smooth mass; flyaway count/curvature range is small. Task-219 adds more/thinner strips (60/guide) — slightly more strip edges in the mass, not more free-flying fibres; silhouette/flyaway status materially unchanged. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-41/41 add a localised **scalp root-shadow colour blend** (crown/whorl + extended hairline/temple + lower centre-part; round-43 slightly strengthens it: part 0.84, front 0.56, temple 0.52, cap 0.76 — a skin-colour blend, not a light-transport model; no cast shadows from the denser stubble or baby hairs). Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-38 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Round-42 keeps coverage roughly comparable (+0.6% macro mean; −0.3% macro-end; hair mean luma +0.6%); no over-darkening. Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-219); round-43 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | 2 `macro-hairline` + 15 macro + 2 crown macros (24 deg, 0.27–0.72 m; hairline ~0.35 m) + round-36 depth-CoC DOF (all 69 frames, 0 hair px blurred; mean 1,490,644 px/frame; 552,053 far/near non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 0–149 px; crown macro 199,780 non-hair subject px; hairline macro foreground face in focus 0 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform; 5 DOF keys/10 maps. Round-42 strand change does not touch post/lighting. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 43 adds the task-222 long-wisp geometry
layer and the `wisp_diagnostics`. **Wisp-band proxy (6 ROIs; v9→v10): wisp<0.40 px
11650→13013 (+1363), coverage 3.4079%→3.8066%
(+0.40 pp), components 485→686 (+201),
dark<0.28 1.6419%→1.7572%, mean luma 0.6088→0.6061;
wisp-band proxy counts dark marks/components, NOT wisps.** **`strand_density` (19 macro
frames):** coverage 40.4315%→40.59% (+0.4%), hair mean luma
-0.0%, hair edge/HF 1.006/1.006, 8×8 LC 1.004; composite
-0.24%/1.022/1.022. **Long wisps are visible as
individual fine curved strands in the hairline/parting/crown macro close-ups — real
geometry, but sparse, strip-like, not a full fibre/baby-hair fringe; strand detail
remains Partial; NOT fixed.** Hairline/parting/crown (v9→v10 non-regression; task-216 fix
retained): **crown** 3620→3239 (10.5%), 1.9695%→1.7622%;
**parting** chignon-macro-part 27.24%→26.15% (4.0%), braid-macro-part
32.73%→30.37% (7.2%), chignon-crown -1.2%; **front-hairline/lower-part
bands** chignon-lower 7.3%, braid-lower 7.8%, lower totals 7.6%; **hairline
macros** 297496→290047 (2.5%; 56.4509%→55.0374%), dark
hair/stubble/wisp 23.0406%→23.0871%. Lower front hairline still pinkish; hairline
silhouette still fairly circular; **crown patch stays reduced, not fixed.** **The dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v9→v10
primary `<0.10` 1075→935 (+13.0%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band), `<0.20`
7715→7965. **Flyaways** remain subtle (MAD 0.93/255, 1.49% px >8; long straight
criss-cross strips unchanged); **tips** fade into finer wisps but recede visible ends
(−8.7%/−5.8% coverage; ~7% frame height) and still read pale at grazing angles;
**head/skin/eyes** not met (generated eyes active; pore/microheight/roughness atlas data
verified reaching the body shader; mannequin skin/scalp/temple exposed by macros; scalp
shadow is a colour blend, not follicles); shadow/translucency approximate; colour
partial; composition/lighting partial; **reference match not met** (8 boards, uncalibrated,
no perceptual score). The verdict is unchanged: **stylised look-dev on a synthetic
mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 43. Each board has the
v10 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v10: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v10: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v10: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v10: bright-pink 27.24%→26.15%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v10 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v10 A/B (`ab_flat`), v9→v10 source-change (`v9_vs_v10`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke` and `scalp_coverage` ROI diagnostics, reference records and bloom/halation
stats are included.

- **Wisp / hairline diagnostics (`wisp_diagnostics`, new round 43; 6 wisp-band proxy ROIs
  on the 2 hairline macros)** — **a dark-mark coverage/component proxy, NOT a wisp count**
  (hair fringe, stubble and occlusion contribute). ROIs (1920×1080): skin-dominated
  forehead bands — chignon (520,960,1280,1075), high-ponytail (500,970,1320,1075); temple
  bands — chignon (1220,900,1380,1060), high-ponytail (1270,950,1380,1075); hairline-
  crossing bands — chignon (600,880,1150,980), high-ponytail (560,880,1300,980). Classes
  as `scalp_coverage`: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40
  & G/R<0.88), broad skin_bright (luma≥0.55 & warm & sat≤0.45), dark_hair (luma<0.28);
  **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run,
  mean luma. before = decoded v9 `v9/`, after = decoded v10 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  11650→13013 (+1363), coverage 3.4079%→3.8066%
  (+0.40 pp), components 485→686 (+201), dark<0.28
  1.6419%→1.7572%, bright-pink 96.4961%→96.1033%, mean
  luma 0.6088→0.6061.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v9→v10 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 11650→13013 (1363), wisp coverage 3.4079%→3.8066% (0.3987 pp), components 485→686 (201), longest horizontal wisp run 45→57 px, dark<0.28 1.6419%→1.7572% (0.1153 pp), bright-pink 96.4961%→96.1033% (-0.3928 pp), mean luma 0.6088→0.6061 (-0.0027); hairline macros: bright-pink mean 56.6%→55.2% (-1.4 pp), dark hair/stubble/wisp 23.0%→23.1% (+0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 7826→8339 (+513) | 14.2291→15.1618 (+0.93 pp) | 233→303 (+70) | 45→57 | 7.1273→7.3218 | 85.48→84.5855 | 0.5738→0.568 |
| chignon-hairline-forehead | forehead | 87400 | 196→196 (+0) | 0.2243→0.2243 (+0.00 pp) | 7→7 (+0) | 17→17 | 0.0195→0.0195 | 99.7746→99.7746 | 0.6461→0.6461 |
| chignon-hairline-temple-right | temple | 25600 | 145→253 (+108) | 0.5664→0.9883 (+0.42 pp) | 32→54 (+22) | 4→6 | 0.0391→0.0508 | 99.4258→99.0117 | 0.5275→0.5253 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 2905→3633 (+728) | 3.9257→4.9095 (+0.98 pp) | 207→315 (+108) | 15→16 | 2.1176→2.5014 | 95.8541→94.8662 | 0.6104→0.6032 |
| high-ponytail-hairline-forehead | forehead | 86100 | 578→578 (+0) | 0.6713→0.6713 (+0.00 pp) | 6→6 (+0) | 37→37 | 0.115→0.115 | 99.3264→99.3264 | 0.632→0.6319 |
| high-ponytail-hairline-temple-right | temple | 13750 | 0→14 (+14) | 0.0→0.1018 (+0.10 pp) | 0→1 (+1) | 0→1 | 0.0→0.0 | 100.0→99.8982 | 0.5097→0.5092 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 11650→13013 (+1363), coverage 3.4079%→3.8066% (+0.40 pp), components 485→686 (+201), dark<0.28 1.6419%→1.7572%, bright-pink 96.4961%→96.1033%, mean luma 0.6088→0.6061; Forehead bands (2 ROIs): wisp px 774→774 (+0), coverage 0.4461%→0.4461% (+0.00 pp), components 13→13 (+0), dark<0.28 0.0669%→0.0669%, bright-pink 99.5522%→99.5522%, mean luma 0.6391→0.6391; Temple bands (2 ROIs): wisp px 145→267 (+122), coverage 0.3685%→0.6785% (+0.31 pp), components 32→55 (+23), dark<0.28 0.0254%→0.033%, bright-pink 99.6264%→99.3215%, mean luma 0.5213→0.5197; Hairline-crossing bands (2 ROIs): wisp px 10731→11972 (+1241), coverage 8.3186%→9.2806% (+0.96 pp), components 440→618 (+178), dark<0.28 4.2535%→4.5566%, bright-pink 91.431%→90.4829%, mean luma 0.5948→0.5882
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v9→v10 | dark hair/stubble/wisp % v9→v10 | mean luma v9→v10 |
  |---|---|---|---|---|
| braid-macro-part | parting | 32.73→30.37 | 9.57→11.85 | 0.438→0.4259 |
| bubble-ponytail-macro-crown | crown | 2.75→2.7 | 52.08→52.2 | 0.3164→0.3142 |
| chignon-crown | crown-parting-view | 32.02→32.4 | 11.13→11.78 | 0.4538→0.4442 |
| chignon-macro-hairline | hairline | 57.68→56.76 | 22.67→22.84 | 0.4665→0.4614 |
| chignon-macro-part | parting | 27.24→26.15 | 16.14→17.94 | 0.437→0.424 |
| high-ponytail-macro-hairline | hairline | 55.44→53.62 | 23.35→23.29 | 0.451→0.4447 |
| sleek-long-macro-crown | crown | 1.22→0.86 | 21.5→22.01 | 0.3956→0.3896 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v9→v10)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v9/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-42 metrics);
  after = v10 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v9/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v9 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.4315%→40.59% (+0.4% relative, +0.16 pp);
  hair mean luma -0.0%; hair edge-energy ratio 1.006; HF ratio
  1.006; 8×8 local-contrast ratio 1.004; composite (9
  keys): luma -0.24%, edge ratio 1.022, HF ratio
  1.022.** Per-view coverage: macro-braid 36.3506→36.3564%,
  macro-end 37.3856→37.3856%, macro-part 57.154→57.4595%,
  macro-crown 20.1745→20.411%, macro-hairline 36.6995→37.1903%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v9→v10 non-regression)**: before = decoded round-42 v9 JPEG in `v9/`, after = decoded
  round-43 v10 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v9 frames (originally captured in round 41 with round-40 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v9→v10 | bright-pink % v9→v10 | mean luma v9→v10 | dark hair/stubble/wisp % v9→v10 | cover % v9→v10 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 1138→801 | 1.22→0.86 | 0.3956→0.3896 | 21.5→22.01 | 98.78→99.14 | +29.6% |
| bubble-ponytail-macro-crown | yes | 90200 | 2482→2438 | 2.75→2.7 | 0.3164→0.3142 | 52.08→52.2 | 97.25→97.3 | +1.8% |
| chignon-macro-part | yes | 68400 | 18631→17885 | 27.24→26.15 | 0.437→0.424 | 16.14→17.94 | 72.76→73.85 | +4.0% |
| braid-macro-part | yes | 64600 | 21144→19620 | 32.73→30.37 | 0.438→0.4259 | 9.57→11.85 | 67.27000000000001→69.63 | +7.2% |
| chignon-crown | yes | 28600 | 9159→9265 | 32.02→32.4 | 0.4538→0.4442 | 11.13→11.78 | 67.97999999999999→67.6 | -1.2% |
| soft-waves-macro-part | no | 78376 | 8344→7705 | 10.65→9.83 | 0.2981→0.2952 | 52.17→53.26 | 89.35→90.17 | +7.7% |
| wolf-cut-macro-part | no | 78376 | 16804→16760 | 21.44→21.38 | 0.3392→0.3389 | 29.65→29.75 | 78.56→78.62 | +0.3% |
| curly-macro-part | no | 78376 | 8746→9211 | 11.16→11.75 | 0.3324→0.3259 | 47.08→47.97 | 88.84→88.25 | -5.3% |
| chignon-macro-hairline | yes | 238000 | 137273→135096 | 57.68→56.76 | 0.4665→0.4614 | 22.67→22.84 | 42.32→43.24 | +1.6% |
| high-ponytail-macro-hairline | yes | 289000 | 160223→154951 | 55.44→53.62 | 0.451→0.4447 | 23.35→23.29 | 44.56→46.38 | +3.3% |
| chignon-macro-part-lower | yes | 28800 | 9328→8643 | 32.39→30.01 | 0.4278→0.4137 | 17.59→19.68 | 67.61→69.99 | +7.3% |
| braid-macro-part-lower | yes | 26600 | 10552→9728 | 39.67→36.57 | 0.4454→0.4315 | 8.45→10.92 | 60.33→63.43 | +7.8% |

  **Crown-macro totals (2 keys)**: bright-pink 3620→3239 (10.5%
  lower); bright-pink 1.9695%→1.7622%; broad bright-skin
  10.117%→8.5294% (15.7%); mean luma 0.356→0.3519;
  dark hair/stubble/wisp 36.5049%→36.8237%; cover 98.0305%→98.2378%.
  **Hairline macros (2 keys)**: bright-pink 297496→290047 (**2.5%**;
  56.4509%→55.0374%); broad bright-skin 5.5% lower; mean luma
  0.4588→0.453; dark hair/stubble/wisp 23.0406%→23.0871%; cover
  43.5491%→44.9626%. **Front-hairline/lower-part bands (2 keys)**:
  19880→18371 (**7.6%**); 35.8845%→33.1606%; mean luma
  0.4366→0.4226; chignon-lower 9328→8643 (7.3%), braid-lower
  10552→9728 (7.8%). **Primary 9 keys**: 369930→358427 (3.1%),
  mean luma 0.4257→0.4166. **All 12 ROIs**: 403824→392103 (2.9%).
  Per-key: chignon-macro-part 18631→17885 (4.0%; 27.24%→26.15%, mean
  luma 0.437→0.424), braid-macro-part 21144→19620 (7.2%;
  32.73%→30.37%, mean luma 0.438→0.4259), chignon-crown 9159→9265
  (-1.2%); soft-waves 7.7%, wolf-cut 0.3%, curly -5.3%.
  **Verdict**: crown-macro bright-pink px 3620->3239 (10.5% lower); hairline-macro bright-pink 297496->290047 (2.5% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 56.5%->55.0% of ROI, mean luma 0.4588->0.4530, dark hair/stubble 23.0%->23.1%); front-hairline/lower-part: chignon-lower 32.4%->30.0% (+7.3%), braid-lower 39.7%->36.6% (+7.8%); parting/crown-view: chignon-macro-part 27.2%->26.1% (+4.0%), braid-macro-part 32.7%->30.4% (+7.2%), chignon-crown 32.0%->32.4% (-1.2%); all 12 ROIs 403824->392103 (+2.9%). chignon-crown px 9159->9265 (+1.2% — essentially unchanged; luma 0.3560->0.3519, dark 36.5%->36.8%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v9→v10 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v9 JPEG in `v9/`, after = decoded v10 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v9→v10 | `<0.12` v9→v10 | `<0.20` v9→v10 | mean luma v9→v10 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 887→775 | 1651→1482 | 4783→4875 | 0.437→0.424 | 6→6 |
| braid-macro-part | yes | 133→120 | 334→326 | 1887→2087 | 0.438→0.4259 | 3→2 |
| chignon-crown | yes | 55→40 | 192→172 | 1045→1003 | 0.4538→0.4442 | 4→3 |
| soft-waves-macro-part | no | 46→34 | 151→162 | 11328→11462 | 0.2981→0.2952 | 2→1 |
| wolf-cut-macro-part | no | 25→23 | 59→59 | 1429→1436 | 0.3392→0.3389 | 2→2 |
| curly-macro-part | no | 152→138 | 452→437 | 14669→14736 | 0.3324→0.3259 | 3→3 |

  **Primary totals**: `<0.10` 1075→935 (+13.0% vs v9; the v9 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2177→1980, `<0.20`
  7715→7965, mean luma 0.4404→0.4283. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-222 long-wisp geometry layer change: v9->v10 primary-ROI dark<0.10 px 1075->935 (-13.0% vs v9; v9 is already the post-task-219 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 7715->7965; mean luma 0.4404->0.4283
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v9 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v9→v10 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v10 studio** over the 69 frames: mean luma 0.183–0.438
  (aggregate 0.278); edge energy 0.0293–0.0740 (aggregate 0.0456);
  high-frequency energy 0.0214–0.0508 (aggregate 0.0319); 8×8 local contrast
  0.0355–0.0736 (aggregate 0.0502). Macro+crown+hairline subset (19 frames):
  mean luma 0.2650; edge 0.0485; HF 0.0332; hair pixels mean 841,675.
  Crown macro (2): mean luma 0.2860; edge 0.0653; hair px mean 423,242.
- **A/B flat→v10** over the 20 flat pairs: mean hair-mask luma shift +0.45%
  (aggregate); edge-energy ratio 1.066; HF ratio 1.063. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v9→v10** (round-42 v9 JPEG evidence, task-219 sources q91/q83 vs round-43 v10,
  task-222 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.1254% avg, hair edge ratio
  0.971, HF ratio 0.984, hair mean abs diff 3.02/255 (range 2.32–3.79);
  background mean abs diff 0.48/255; background edge/HF ratios
  1.955/1.616 avg (background edge ratio inflated because the v9 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v10**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,490,644 pixels/frame blurred; 552,053 far/near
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
  5,084,133); mean added 0.82/255, maximum added 42.6/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-41/41 shadow +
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

## 6. Round-43 changes, long-wisp evidence, diagnostics, and reproduce

- **Long-wisp geometry layer (task-222, source-only; no new controls/schema/presets;
  guide topology/60 strips/stubble/shadows unchanged)**: ~1,800–2,800 fine curved wisps
  (8–28 mm; radius 0.045–0.13 mm; 3–6 segments; gentle curl/bend + gravity; lighter
  pigment/exposure; tapered tip; anchored on hairline/temple, parting seam, crown/whorl;
  attached to nearest guide root/scalp pose like stubble; static rest seed; no face/ear/
  neck; bounded budget) integrated in the stubble/ribbon mesh + LOD/partition/bounds.
  Exact counts, source change and the generator's quick A/B are in `docs/hair-ribbons.md`
  Round-43 section. **Measured v9→v10 here**: wisp-band proxy wisp<0.40 px
  11650→13013 (+1363), coverage 3.4079%→3.8066%
  (+0.40 pp), components 485→686 (+201),
  dark<0.28 1.6419%→1.7572%; hairline macros bright-pink
  56.4509%→55.0374% (2.5%), dark hair/stubble/wisp 23.0406%→23.0871%;
  chignon-macro-part 27.24%→26.15% (4.0%), braid-macro-part 32.73%→30.37%
  (7.2%), chignon-crown -1.2%; lower chignon-lower 7.3%, braid-lower
  7.8%; crown 10.5%.
- **New `wisp_diagnostics`**: 6 fixed wisp-band proxy ROIs (forehead ×2, temple ×2,
  hairline-crossing ×2) on the 2 hairline macros; bright-pink / broad skin_bright /
  dark_hair classes, wisp<0.40 px, 4-connected components, longest horizontal run, mean
  luma; before decoded v9 `v9/`, after decoded v10 `frames/`; `hairline_roi_cov` for
  hairline macros / macro-part / chignon-crown / crown macros. Independent recompute
  guards: all 6 wisp-band ROIs recomputed from shipped v9/ + frames/ JPEGs via sips→BMP
  (bright_pink, skin_bright, dark_hair, wisp_px, components, longest run, mean luma);
  coverage arithmetic verified; hairline_roi_cov matched to scalp_coverage.
- **Existing diagnostics re-baselined**: `strand_density` 19 macro frames (before = v9
  snapshot `v9/frame_stats.json`; composite luma recompute for all 9 keys; composite
  edge/HF on chignon-macro-part); `scalp_coverage` 12 ROIs (v9→v10; guards: primary keys
  lower or non-material-change with verdict note where applicable; lower-band >=5%
  non-regression; hairline keys allowed non-material change, verdict must state "did
  NOT materially drop" when <10%); `dark_stroke` (v9→v10; `<0.10` 1075→935,
  +13.0%; longest run 6→6 px; verdict "remains gone/stable").
- **`v9/` + `v9-v10-sheet.jpg`**: 30 round-42 v9 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v9/frame_stats.json` (69-frame v9 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged. `v8/` removed.
- **Frozen hashes**: hair_scalp.rs **1af575d2…** (long-wisp layer in `ScalpStubble.wisps`;
  no separate hair_wisps.rs), hair_ribbons.rs **ab6b7fbc…**, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/
  emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…, female_material.wgsl
  e7e3feba…, hair_generator.rs 18f30811…, hair_ribbons.wgsl c5c71dec…, female_hair.rs
  47d379c4…, hair_generator_tests.rs f7495c19…; lookdev sources (hair_lookdev.rs,
  camera.rs, metrics.rs, sheet.rs, post.rs, args.rs, provenance.rs, refs.rs),
  tools/render_hair_lookdev.py, tools/test_hair_lookdev.py and all 44 sources /
  153 outputs hashed in `provenance.json`. `docs/hair-ribbons.md`
  **a9c28605……** at final refresh (includes the task-222 Round-43 section + the
  round-43 v10 addendum). **Task-222 final gallery**: 46 presets rest+relaxed, validation
  PASS, determinism 0 mismatches, 0 flags, 35.3 MiB compact 960×540, binary 88d52d7d…;
  **minima 0.2338/0.2549/0.2338, floors 0.22/0.22/0.21 unchanged, margins
  +0.0138/+0.0349/+0.0238**; full lib 335 passed, ribbons 24/24, catalogue geometry
  PASSED, Python gallery 41 OK / presets 14 OK; tool render_hair_gallery.py a3c4cbe7….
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
  python3 tools/test_hair_lookdev.py              # manifest, docs, wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
