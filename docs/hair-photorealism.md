# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 38, task-207/208; look-dev v5 with macro reference boards): the current
hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic.**
It is not a photoreal human-hair render, no photograph-reference validation has been
performed, and all presentation work is **image-space post**: it does not change hair
geometry, BSDF, lighting, AO/self-shadow or physics and adds no hair detail. Round 38
(v5) keeps the round-36/v4 post chain **unchanged** (portrait post + real-depth-CoC
subject-aware DOF, hair pinned sharp), rebuilds on the frozen **task-207** sources
(soft tapered tip alpha, braid/gathered 6-sub-fibre definition, a dark-stroke
mitigation attempt, flyaway restraint — **the visual effect of the braid/stroke/
flyaway changes is subtle, and the dark-stroke mitigation did NOT visibly reduce the
stroke; see the verifier38 correction in §1/§2/§6**), keeps the 15 macro views and
adds **4 new licensed Pexels close-up macro reference boards** next to the 4 base
style boards. The plan
remains to stop calling this work "photoreal" — historical preset/section names are
kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(65 v5 frames = 10 presets x 5 base views + 5 macro presets x 3 macro views, 1920x1080
4x MSAA on Metal; 20 flat-grey A/B captures; 20 round-37 v4 before-frames in `v4/`;
flat-vs-v5 and v4-vs-v5 sheets; `macro-contact-sheet.jpg`; 12 depth/CoC maps; **8
reference boards = 4 base style boards + 4 new macro close-up boards**; metrics/
provenance/logs; **36.94 MiB**, 41 sources / 138 outputs; raised budget 36–40 MiB).
Reference photos and credits: `.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro views are not a fix: they
are closer, hair-focused evidence that makes the remaining defects (painted strand
stripes, sparse rootlet dashes, pale/grazing tips, residual dark seam line, mannequin
scalp) more visible. The new macro boards add close-up references for those frames —
still qualitative, still not calibrated.

Round-38 presentation layers, all image-space and all **not** evidence of realism:

- **v5 = round-36 post chain unchanged** (no new post parameter): portrait chain
  (procedural backdrop/floor/practical discs blurred as a background layer,
  hair-weighted linear bloom + warm halation, refined filmic tone/contrast/saturation,
  vignette, deterministic 2/255 grain) **plus** round-36 subject-aware depth-CoC DOF:
  one extra 1x `Depth32Float` pass per view (same renderer/geometry/camera/clear/draws;
  the renderer does not retain its MSAA depth) is read back (linear view depth, near
  0.01 m, far 10 m); focus = camera target distance; `CoC_px = 9*clamp((rel-0.22)/
  (1-0.22),0,1)^1.3`; pixels blend toward a Gaussian-blurred copy (sigma 4.05 px) by
  `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0 before JPEG encoding**; no
  frame (0/65) reports blurred hair pixels. In-focus face/eyes stay sharp; far
  background, far non-hair subject and near foreground are defocused.
- **DOF limits (unchanged)**: depth-driven image-space CoC blend after the render, not
  ray-traced lens bokeh; no aperture/cat-eye shape; no fake foreground occlusion; not
  a physically modelled lens. It is *not* used to soften hair: hair is pinned sharp.
- **Macro views and DOF caveat**: `macro-braid` = hair-only 24 deg plait/strand-body
  closeup; `macro-end` = hair-only lowest tip-cluster closeup (for chignon the ends are
  coiled in the bun); `macro-part` = **head-included** 24 deg top-front crown/parting/
  hairline closeup so the scalp skin under the stubble is visible. Cameras are refit
  from the actual framed hair-subset bounds (bbox centre, whole subset inside frame
  with margin; **0.27–0.72 m** at 24 deg), so the framed subset is not cropped. The
  hair-only macros (`macro-braid`, `macro-end`) have **no real backdrop** — their
  "background" is only the empty **clear-colour gradient** (blurred pixels are that
  clear field; "background defocused" is vacuous there). Only `macro-part` and base
  views with head/backdrop have a real backdrop. In `macro-part` only **0–149**
  non-hair subject pixels (far crown/scalp rim) get CoC → the head/scalp is
  **essentially sharp**, not defocused. Macro frames are JPEG q86 (base q93).
- **v4-before and v4-v5 sheet are NOT a post A/B**: post parameters are identical in
  v4 and v5, and both base flat views are q93 JPEG. `v4/` (20 flat views, task-204
  sources) vs v5 (task-207 sources) is a **JPEG-domain source-change comparison**
  (task-207 soft-tip alpha / 6-sub-fibre braid / dark-stroke mitigation / flyaway
  restraint + JPEG). Deltas: hair mean luma change +0.03% avg, hair edge ratio 0.998,
  HF ratio 1.010, hair mean abs diff 2.39–6.67/255; background mean abs diff
  0.48/255, background edge/HF ratios 1.61/1.38 (JPEG re-encode at q93 plus small
  edge changes from the source tweaks; no backdrop change). These are not quality
  scores.
- **Verifier38 correction (pixel measurements of the round-38 source fixes)**:
  **dark stroke** — dark core (<0.10 luma px): chignon-macro-part 3,572→4,367
  (+22%), braid-macro-part 2,289→2,778 (+21%), chignon-crown 470→526; broad dark
  area (<0.20): 13,229→10,848 (crown 3,640→2,477); the same angular dark polyline is
  present and braid v5 is visibly thicker/longer → **mitigation attempted but NOT
  visibly reduced; thick dark crossing arc remains an unresolved defect; true cause
  unconfirmed/open; no 3-way A/B evidence checked in**. **Braid** — v4→v5 hair mean
  abs diff 0.97/255, 4.1% of hair-mask px >8/255 → **visual change subtle / not
  clearly discernible at review scale; still twisted ribbon bundle**. **Flyaway** —
  v4→v5 hair mean abs diff 0.93/255, 1.49% px >8; code reduces input amplitude/
  direction (displacement can reach ~1.38× amplitude; input 4–14 mm) but **visual
  change subtle; long straight criss-cross strips remain essentially unchanged**.
  **Tip fade** — works, but hair-mask coverage drops soft-waves-macro-end
  741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%); visible
  ends recede ~7% of frame height → **trade-off: visible ends recede/soften
  intentionally; NOT "length unchanged"**.
- **Round-36 DOF proof history / JPEG caveat**: raw-RGBA v2→v3 hair mean abs diff 0.0
  and hair edge/HF ratio 1.000 in every pair; shipped q94 JPEGs then showed only
  block-edge bleed at hair edges (5.11% hair-mask px, max 11/255, 0 after eroding
  8 px; interior identical). No v2 pair exists in v5; hair protection is structural
  (CoC pinned 0) and recorded per frame (`dof.hair_pixels_blurred = 0`).

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change. Round-38
changes are **source-only** (task-207) plus the 4 new macro reference boards.

## 2. Acceptance rubric — current status (round 38, after task-207 macro polish)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-38 look-dev frames (incl. macros + new macro references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-207 raises gathered/braid sub-fibres **4→6** (phase offset 0.62→1.05 lobe, lane inner_base ×1.28 cap 0.30, per-filament lobe-width wobble clamp 0.08–0.33, gap base 0.55→0.66, exposure range 0.78–1.14, tint amp 0.20→0.30, tangent/normal jitter ×1.28/1.30; fringe 2 / default 3 unchanged, topology unchanged). In `braid-macro-braid` the code uses 6 sub-fibres, but the **visual change is subtle / not clearly discernible at review scale** (v4→v5 hair mean abs diff 0.97/255, 4.1% px >8); the braid still reads as a **twisted bundle of flat ribbon strips**, not individual free plait strands; gaps are painted, not real fibre separation; no per-fibre silhouette or fibre-level taper. `soft-waves-macro-braid` still shows broad parallel painted stripes on ribbon sheets; `wolf-cut-macro-braid` still shows stacked ribbon ends (softened) and criss-cross strips. The NEW macro reference (`board-macro-braid`, bridal plait with pearls) shows the gap: irregular loose strands, individual flyaways, real depth/translucency and fibre-level highlights at the edges vs the render's uniform painted striations and smooth ribbon silhouette. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, fibre-level anti-aliasing and LOD; order-of-magnitude more groom detail and budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark-stroke mitigation attempted, NOT visibly reduced; still not met** | Task-207 dark-crossing-stroke mitigation: the suspected cause is long seam-rooted guides (seam≈1, roots ~(±0.01, 0.78, 0.13) sweeping across the part) whose round-35 seam width boost hit the 1.0 root cap + dark root exposure over ~25 mm root arc; the seam width boost is **retired** (long seam base 0.62), seam exposure lift `+0.55·seam·(1−ramp(t/0.10))` toward 1.0 (0.50→0.65→≈0.84 at root) and seam root radius ×0.45 at root fading to 1.0 by 9% arc. The pre-existing **dark crossing ribbon stroke** across the forehead/parting seam: mitigation was **attempted** (retired seam width boost, seam exposure lift +0.55, seam root radius ×0.45), but the shipped v5 frames **do NOT show the claimed reduction** — dark core (<0.10 luma px) is at least as dark/wide as v4 (chignon-macro-part 3,572→4,367 px, +22%; braid-macro-part 2,289→2,778, +21%; chignon-crown 470→526); the broad dark area (<0.20) is slightly smaller (13,229→10,848; crown 3,640→2,477), and the same angular dark polyline is present with braid v5 visibly thicker/longer. The true cause remains unconfirmed/open; the **thick dark crossing arc stays an unresolved defect**; no 3-way A/B evidence was checked in. Stubble v2 is unchanged from round 37: 5,600 clustered rootlets (1–3-stub clusters; tangent-plane jitter ±0.55 mm/axis primary (≈±0.78 mm radial) / ±2.25 mm/axis mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm), crown/whorl +2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm), hairline +1.0; 2,157 scalp triangles / 0.03258 m² post ear/sideburn exclusion; 38,924 verts / 83,172 indices ≈2.1%); `chignon-macro-part` / `wolf-cut-macro-part` show clustered dark rootlets reaching the part line, **stubble fills the parting instead of a clean smooth pink field, though a pink band is still visible with dashes over it**; no solid cap; hairline/temple stubble visible; fringe roots finer (short feather 0.26, cap 0.86). **Still not met**: the rootlet layer is sparse — skin is clearly visible between/around the short dark dashes; clusters read as short rootlet dashes, not dense irregular follicular emergence with baby hairs; crown/whorl stubble is mostly hidden; crown patches remain (`sleek-long`, `bubble-ponytail`); the hairline silhouette is still circular; no baby hairs; the NEW `board-macro-part` reference (hands braiding roots along a parted scalp) shows real scalp texture/root emergence/hands vs the mannequin's smooth pink scalp, dashes and a thick dark crossing ribbon stroke (unresolved). | Groomed hairline with irregular density/angle, dedicated baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was side/back 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75 (was 0.26–0.70), sideways curl 0.18 (was 0.28), long guides (>0.35 m) amplitude ×0.82, and extra `fly_long = flyaway·ramp((length−0.28)/0.22)` suppression: radius −0.12, exposure −0.12, visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude; input amplitude 4–14 mm), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; flyaway count/curvature range is small. The new macro references (bridal braid, curly, wavy ends) show natural loose stray fibres and a translucent halo that the render lacks. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp (stubble casts no visible scalp shadow), no translucency through wisp tips. The new macro references (e.g. bridal braid, wavy ends) show light transmitted through thin strands and soft occlusion; the render remains flat. Bloom/halation is additive glow, not transported light; depth-CoC is focus, not light transport. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into strand alpha/coverage (1.0 for arc ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-37 tip pigment/exposure blend (0.55 over last 28%, exposure −20%), shader `tip_dim = 1−0.35·smoothstep(0.76,1,arc)` and CPU `tip_alpha_fade` mirror tests. In `braid-macro-end` / `soft-waves-macro-end` the ends fade into finer tapered translucent wisps and the stacked-tab look is softened — the fade **works**, but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), with visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). **Still not met**: tips still read pale/grey and slightly ghostly at grazing angles against the dark backdrop; highlights are still broad smooth bands, `salt-and-pepper` reads as speckled noise, dark hair loses internal detail and several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. The `board-macro-end` wavy-ends reference shows natural colour gradient + soft translucent tips; `board-macro-curly` shows natural curl clump definition/highlights. | Per-fibre pigment and highlight variation, more accurate cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + generated sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers, defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no new wiring/material edits were needed, no fake post pores. **Still not met**: the head is a synthetic mannequin — `macro-part` exposes smooth flat scalp/skin with mottled patches, a pink band under stubble dashes, sparse simple brows/lashes, simple mouth/expression, uncanny proportions. The new `board-macro-part` reference shows natural scalp texture, root emergence and hands, underlining the gap. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | Round-38 adds **4 new macro reference boards** and keeps the 15 macro closeups (24 deg, 0.27–0.72 m after bbox refit; focus on hair; hair sharp; `macro-part` includes the scalp — DOF caveats in §1) plus the round-36 depth-CoC subject-aware DOF (all 65 frames: 0 hair pixels blurred; mean 1.50 M px/frame blurred; 358,163 far/near non-hair subject pixels; focus 0.24–1.61 m; macro-part non-hair blur 0–149 px → head/scalp essentially sharp) and the round-35 portrait chain (floor/pool/bokeh backdrop, hair-weighted bloom/halation — 65/65 frames have highlights, bounded; tone/vignette/grain). **Still missing**: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows cast on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render (explicit 1x pass because the renderer does not retain MSAA depth); backdrop is procedural; grain is uniform; macro framing is 24 deg, not a true 1:1 macro; v5 adds no new post parameter. The macro references show natural soft studio/daylight, shallow DOF and real lens rendering that the synthetic studio rig does not reproduce. | Real studio HDRI/area-light rig with soft shadows and bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping; keep post clearly separated from render evidence. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** now: 4 base style boards (unchanged) + **4 new macro close-up boards** (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). The macro pairs are closer in framing (close-up hair detail) and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. There is no matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score and no user study. Nobody has rated these images as photorealistic; this document asserts the opposite. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render); iteration against measured gaps. |

**Bottom line: 0 of 8 criteria are met.** Round 38's source polish is **modest and
mixed** (verifier38 pixel checks):
**soft tapered tips** — the alpha fade works (ends fade into finer tapered translucent
wisps, stacked-tab look softened), but visible ends **recede/soften**: hair-mask
coverage drops −8.7% (soft-waves-macro-end) / −5.8% (braid-macro-end) and ends recede
~7% of frame height; grazing tips still read pale/grey;
**strand detail / braid** — the code uses 6 sub-fibres, but the visual change is
**subtle / not clearly discernible at review scale** (hair mean abs diff 0.97/255,
4.1% px >8) and the braid is still a twisted ribbon bundle on flat strips;
**dark crossing stroke** — mitigation attempted (seam width boost retired, seam
exposure lift +0.55, seam root radius ×0.45) but the shipped v5 frames **do NOT show
the claimed reduction**: dark core is at least as dark/wide as v4
(chignon-macro-part 3,572→4,367 px, braid-macro-part 2,289→2,778, chignon-crown
470→526; broad <0.20 slightly smaller), the same angular polyline is present and braid
v5 is visibly thicker/longer — true cause remains unconfirmed/open; the **thick dark
crossing arc stays an unresolved defect**; no 3-way A/B evidence was checked in;
**flyaways** — code reduces input amplitude/direction but the visual change is subtle
(hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips
remain essentially unchanged**.
**Hairline/parting/scalp** remains partial: clustered stubble
fills the parting instead of a clean smooth pink field, though a pink band is still
visible with dashes over it, skin shows between rootlets, crown/whorl stubble is
mostly hidden, crown patches remain and the hairline is circular. **Head/skin/eyes**
remains not met (generated eyes active; pore/microheight/roughness atlas data verified
reaching the body shader; the mannequin scalp/skin is exposed by the macros and the
new macro references). Shadow/translucency remains approximate; colour partial;
composition/lighting partial (DOF/framing improved, no HDRI/area lights/ray-traced
bokeh); **reference match not met** — 8 boards, still uncalibrated, with the 4 new
macro boards making the fibre/scalp/tip gaps more concrete. The verdict is unchanged:
**stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are now **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards
(round 34) and 4 **NEW macro close-up boards** (round 38). Each board has the v5
render on the left, the licensed Pexels photograph on the right, credit captions and a
printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with short dark parting stubble in studio light; different texture/pose/colour. |

### NEW macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of the synthetic low rope plait on a dark studio gradient. Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face. Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a pink scalp band, a thick dark crossing ribbon stroke (unresolved defect), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro. Different person/hair/skin/hands/light/lens/post. |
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
pair. The macro pairs are closer in framing and make the gaps concrete (real fibre
detail/loose strands, natural scalp/roots, soft translucent tips, natural light/lens),
but they are still qualitative prompts, not a similarity score, perceptual validation
or evidence of photorealism.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per v5 frame, display-referred statistics over the
hair mask (from a hair-only render vs the flat clear colour): mean/percentile Rec.709
luma, mean RGB, saturation, edge energy (mean absolute luminance gradient),
high-frequency energy (mean |luma − 3×3 mean|), 8×8 local contrast, edge pixels,
clipped fraction. Flat→v5 (`ab_flat`), v4→v5 source-change (`v5_vs_v4`), per-frame
DOF stats (`dof`), macro camera stats, reference records (base + macro) and
bloom/halation stats are included.

- **Hair-mask v5 studio** over the 65 frames: mean luma 0.179–0.406 (aggregate 0.264);
  edge energy 0.0243–0.0639 (aggregate 0.0403); high-frequency energy 0.0171–0.0435
  (aggregate 0.0281); 8×8 local contrast 0.0307–0.0660 (aggregate 0.0455).
  Macro subset (15 frames): mean luma 0.2458; edge 0.0404; HF 0.0276; hair pixels
  mean 0.90 M.
- **A/B flat→v5** over the 20 flat pairs: mean hair-mask luma shift −6.22%..+6.24%
  (aggregate +0.38%); edge-energy ratio 1.036–1.136 (aggregate 1.068); HF ratio
  1.039–1.143 (aggregate 1.064). Uniform 2/255 grain + subtle bloom/tone; no sharpening
  or texture synthesis.
- **v4→v5** (round-37 v4 JPEG evidence, task-204 sources q93 vs round-38 v5, task-207
  sources q93; **JPEG-domain source-change comparison, not a post A/B**): hair mean
  luma change +0.03% avg, hair edge ratio 0.998, HF ratio 1.010, hair mean abs diff
  2.39–6.67/255; background mean abs diff 0.48/255; background edge/HF ratios 1.61/1.38
  (JPEG re-encode + small edge changes from tip/flyaway/stroke tweaks; no backdrop
  change). No perceptual verdict may be drawn from these deltas.
- **DOF integrity v5**: 0/65 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,499,118 pixels/frame blurred; 358,163 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.61 m; depth from one extra
  1x `Depth32Float` pass per view (near 0.01 m, far 10 m; deadzone 0.22; max CoC 9 px;
  falloff 1.3; sigma 4.05 px). Macro cameras 0.271–0.721 m at 24 deg. **Caveat**:
  "background defocused" is meaningful only where a real backdrop exists (base views
  with head/backdrop and `macro-part`); the hair-only macros (`macro-braid`,
  `macro-end`) blur only the empty clear-colour gradient (their
  `background_pixels_blurred` is just that clear field). In `macro-part` only 0–149
  non-hair subject pixels (far crown/scalp rim) are blurred → the head/scalp is
  essentially sharp. v2 background-layer proof (round 35): HF ratio 0.221, edge 0.979.
- **Bloom/halation**: 65/65 frames have highlight pixels above threshold (sum
  3,243,290); mean added 0.64/255, maximum added 42.6/255 (bounded by max_added 0.40
  linear); additive, hair-weighted, not part of the hair-mask statistics.
- **Reference whole-image** statistics over the 8 references (face/background/model
  included, NOT directly comparable to hair-mask render stats): mean luma 0.196–0.861;
  edge energy 0.0043–0.0142; high-frequency energy 0.0018–0.0085; 8×8 local contrast
  0.0130–0.0269. The macro reference end photo is a bright blonde hair mass on a light
  backdrop (luma 0.861); the base and macro sets are not statistically comparable.
  Reference photographs are much softer than the crisp ribbon renders; qualitative
  signal only, not a perceptual score.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/HF energy is not "more realistic";
  DOF/bloom change presentation, not hair structure.

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); denser irregular follicle stubble/root emergence with scalp
   contact shadows; groom authoring and LOD.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS (the pore/microheight/
   roughness atlas data already reaches the shader, but atlas resolution + analytic
   BSDF are not photoreal), natural eyes/brows/lashes, expression; hairline/parting
   solved together with the scalp; clothing and full-character composition.
4. **Camera/colour pipeline**: ray-traced lens bokeh/aperture shape (the depth-CoC is
   an image-space approximation), calibrated exposure/tone-mapping, real studio
   backdrop; sensor-realistic grain.
5. **Matched reference validation**: capture references matching style/pose/lighting/
   camera incl. **macro close-ups** (fibre detail, scalp/roots, tips); pre-registered
   perceptual study with explicit thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-38 changes, macro reference boards, task-207 facts, and reproduce

- **4 NEW macro reference boards (8 total)**: `macro-braid` (braid-macro-braid vs
  Burak Evlivan 29858713), `macro-curly` (curly-macro-braid vs Eric QUINONES 35721587),
  `macro-part` (chignon-macro-part vs Vurzie Kim 15576674), `macro-end`
  (soft-waves-macro-end vs RDNE Stock project 6923472). New JPEGs + CREDITS/EXIF notes
  in `references/`; every macro board prints **NOT A CALIBRATED MATCH** and a mismatch
  note; base boards' captions refreshed to "STUDIO POST V5". All 8 Pexels License.
- **Task-207 frozen sources (round-38 polish, source-only; post unchanged)**:
  (1) soft tapered tips — WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)`
  multiplied into strand alpha/coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip;
  stacks with geometric taper, round-37 pigment/exposure blend, `tip_dim`; CPU
  `tip_alpha_fade` mirror tested). **Trade-off (verifier38)**: hair-mask coverage
  drops soft-waves-macro-end 741,095→676,698 px (−8.7%), braid-macro-end
  179,287→168,963 (−5.8%), visible ends recede ~7% frame height (intentional
  end softening/cut-shorter effect; not "length unchanged"); (2) gathered/braid
  sub-fibres **4→6** (phase 1.05,
  lane inner_base ×1.28 cap 0.30, lobe wobble clamp 0.08–0.33, gap 0.66, exposure
  0.78–1.14, tint amp 0.30, tangent/normal jitter ×1.28/1.30; fringe 2/default 3;
  topology unchanged) — **visual change subtle (v4→v5 hair MAD 0.97/255, 4.1% px >8);
  braid still twisted ribbon bundle**; (3) dark crossing stroke — long seam-rooted
  guides, seam width boost retired (base 0.62), seam exposure lift
  `+0.55·seam·(1−ramp(t/0.10))`, seam root radius ×0.45 fading to 1.0 by 9% arc →
  **mitigation attempted, but shipped v5 frames do NOT show the claimed reduction**:
  dark core (<0.10) chignon-macro-part 3,572→4,367 (+22%), braid-macro-part
  2,289→2,778 (+21%), chignon-crown 470→526; broad (<0.20) 13,229→10,848 (crown
  3,640→2,477); same angular dark polyline, braid v5 visibly thicker/longer; true
  cause unconfirmed/open; **thick dark crossing arc stays an unresolved defect**; no
  3-way A/B evidence checked in; (4) flyaway restraint — direction
  up·(0.55+0.45r)+side·(r−0.5)·0.65+back·(r−0.5)·0.45, amplitude 4–14 mm, release
  0.35–0.75, sideways curl 0.18, long guides ×0.82, extra `fly_long` radius −0.12 /
  exposure −0.12 / visibility −0.10 — code reduces input amplitude/direction
  (displacement can reach ~1.38× amplitude), but **visual change subtle (v4→v5 hair
  MAD 0.93/255, 1.49% px >8) and long straight criss-cross strips remain essentially
  unchanged**. Hashes: hair_ribbons.rs 6244ab16…, hair_scalp.rs
  207ad01b…, curves e1934616…, emit f1a8c8f1…, hair_ribbons.wgsl c5c71dec…, follower
  3a58e7a1…, female_hair.rs 47d379c4…; docs/hair-ribbons.md **efb0226c…** at final
  refresh (lookdev provenance). Task-207's final frozen-tree gallery validated 46
  presets rest+relaxed (validation PASS, determinism 0 mismatches, 0 flags, 35.3 MiB):
  measured minima 0.2435 (chignon vs low-twist, all/variant) and 0.2658 (braided-crown
  vs fishtail-crown, style) against floors 0.22/0.22/0.22 (margins
  +0.0235/+0.0458/+0.0235).
- **v4-before / source-change comparison**: round-37 v4 frames (task-204 sources, q93)
  kept in `v4/`; `v4-v5-sheet.jpg` is a JPEG-domain source-change comparison (post
  identical; q93→q93), not a post A/B. Round-36 raw-RGBA v2→v3 proof + JPEG block-edge
  caveat remain history (§1). `v4/` and `v5` share the same 15 macro frames / bbox-refit
  cameras; DOF caveats kept (hair-only macros clear gradient; macro-part non-hair blur
  0–149 px → head/scalp essentially sharp).
- **Skin microdetail verification (round 37, unchanged)**: verified ACTIVE —
  `female_material.wgsl` samples the atlas parameter half (`material_uv = uv +
  (0.5,0)`): `parameters.r` roughness → `skin_area_highlight` GGX (0.15–0.9),
  `parameters.g` oil/sebum, `parameters.b` microheight → `filtered_microheight`
  normal gradient; `atlas_for_parameters` packs them from FaceParameters
  (`skin_pores=1.0`, `skin_makeup=1.0`). Not tint-only; no new wiring/material edits
  or post-space pores added. Generated eyes/brows/lashes untouched.
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  python3 tools/render_hair_lookdev.py            # render + 8 reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, determinism rerun (incl. macros), DOF proof
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
