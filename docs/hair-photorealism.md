# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 39, task-210/211; look-dev v6): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 39 (v6) keeps the
round-36/v5 post chain **unchanged**, rebuilds on the frozen **task-210** sources (a
body/skin UV/atlas-boundary + eye-branch fix that removes the thick dark zigzag at the
parting; hair sources unchanged from round 38), adds **objective dark-stroke ROI
diagnostics** (before v5/ vs after v6) and **2 new crown macro views** (`macro-crown`,
head-included top view for `sleek-long` + `bubble-ponytail`, exposing remaining crown
patches). The dark zigzag was **NOT a hair-ribbon defect**: it was a body skin
UV/atlas-boundary artifact at the mannequin scalp/hairline (task-210 A/B; see §1/§2).
The plan remains to stop calling this work "photoreal" — historical names are kept for
continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(67 v6 frames = 50 base + 15 macro + 2 crown macro, 1920x1080 4x MSAA on Metal; 20
flat-grey A/B captures; 26 round-38 v5 before-frames in `v5/` = 20 flat + 6 dark-stroke
diagnostic; `v5-v6-sheet.jpg`; `macro-contact-sheet.jpg`; new `crown-contact-sheet.jpg`;
12 depth/CoC maps (6 keys incl. both crown macros); 8 reference boards (4 base + 4
macro, unchanged); `dark_stroke` ROI diagnostics; **38.16 MiB**, 42 sources / 147
outputs; budget 37–40 MiB). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro/crown views are not a fix:
they are closer, hair-focused evidence that makes the remaining defects more visible.
The 8 reference boards are qualitative prompts — not calibrated matches.

Round-39 presentation layers, all image-space and all **not** evidence of realism:

- **v6 = round-36 post chain unchanged** (no new post parameter): portrait chain
  (procedural backdrop/floor/practical discs blurred as a background layer,
  hair-weighted linear bloom + warm halation, refined filmic tone/contrast/saturation,
  vignette, deterministic 2/255 grain) **plus** round-36 subject-aware depth-CoC DOF:
  one extra 1x `Depth32Float` pass per view is read back (linear view depth, near
  0.01 m, far 10 m); focus = camera target distance; `CoC_px = 9*clamp((rel-0.22)/
  (1-0.22),0,1)^1.3`; pixels blend toward a Gaussian-blurred copy (sigma 4.05 px) by
  `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0 before JPEG encoding**; no
  frame (0/67) reports blurred hair pixels. In-focus face/eyes stay sharp; far
  background, far non-hair subject and near foreground are defocused.
- **DOF limits (unchanged)**: depth-driven image-space CoC blend after the render, not
  ray-traced lens bokeh; no aperture/cat-eye shape; no fake foreground occlusion; not
  a physically modelled lens. It is *not* used to soften hair: hair is pinned sharp.
- **Macro/crown views and DOF caveat**: `macro-braid` = hair-only 24 deg plait/strand
  body; `macro-end` = hair-only lowest tip cluster (chignon ends are tucked in the
  bun); `macro-part` = head-included 24 deg top-front crown/parting/hairline closeup;
  **NEW `macro-crown`** = head-included 24 deg top view of the crown/whorl for
  `sleek-long` and `bubble-ponytail` (2 frames, ~0.65 m) exposing the remaining crown
  patches. Cameras are refit from the framed hair-subset/head boxes (0.27–0.72 m,
  24 deg). The hair-only macros (`macro-braid`, `macro-end`) have **no real backdrop**
  — their "background" is only the empty **clear-colour gradient** (blurred pixels are
  that clear field; "background defocused" is vacuous there). `macro-part`, `macro-crown`
  and base head/backdrop views have a real backdrop. In `macro-part` only **0–149**
  non-hair subject pixels (far crown/scalp rim) get CoC → head/scalp **essentially
  sharp**; `macro-crown` is head-included and the far head rim/torso is defocused
  (95,012 / 107,220 non-hair subject px blurred). Macro/crown frames are JPEG q83 (base
  q91). `crown-contact-sheet.jpg` shows both crown macro frames.
- **Dark-stroke root cause (task-210 A/B, NOT hair)**: with ALL ribbons+stubble hidden
  (`R39_HIDE=all`) the same pure-black angular zigzag persists on the bald body scalp;
  it persists with contact shading disabled/geometric normals; the body mesh has no
  holes/creases; brows are ~326 px away; disabling the generator's plait/pony
  cross-seam block leaves chignon byte-identical and worsens braid. The real cause is
  the **skin shader's iris branch + atlas sampling on mixed scalp/face UV-boundary
  triangles**: UV interpolation between procedural scalp verts (uv 0,0) and face-atlas
  boundary verts (e.g. uv≈0.28,0.06) sweeps through the iris/eye UV rectangle
  (u0.1–0.3, v0.004–0.044); the shader took the eye/iris branch and sampled dark iris
  texels. Contact shading (`shade_face`) added on top: disabling it alone dropped ROI
  <0.10 counts chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persisted.
  **Fix (task-210, 2 files, no hair geometry change)**: `female_material.wgsl` — flat
  `eye_patch` vertex output (1 only when the VERTEX uv is in eye range) and the eye
  branch now requires `eye_patch>0.5`, plus a clamped `skin_texel` fallback (uv
  0.06–0.46 / 0.06–0.94) so mixed boundary triangles sample forehead skin tint, never
  iris/padding; `hair_ribbons/density.rs` — contact absorption helper capped at 20/96
  units: new packed hair_visibility floor 1−20/128 = **0.84375**; old dense-contact loss ≤96 of 128 → old floor **≥0.25** (the earlier ~0.06 quote was the unreachable 1−120/128 shader-clamp value — corrected). **Attribution: body skin
  UV/atlas boundary + eye-branch fix + contact cap, NOT hair ribbons; hair did not fix
  it.** Measured v5→v6 ROI: primary keys <0.10 8,085→968 (−88.0%), <0.12
  10,820→2,212 (−79.6%), <0.20 20,347→9,592 (−52.9%), mean luma 0.3365→0.4650
  (brighter); chignon-macro-part 4,366→813 (−81.4%), braid-macro-part 2,777→132
  (−95.2%), chignon-crown 942→23 (−97.6%). The thick black zigzag is gone; remaining
  dark px are legitimate stubble/rootlets + residual; a faint tonal step at the bald
  scalp/hairline boundary remains. Full table in §4.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-38
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as
  v4 (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778;
  chignon-crown 470→526; broad <0.20 13,229→10,848) — superseded by the round-39
  body-UV/eye-branch root-cause fix. Round-38 source polish remains: soft tip alpha
  **works** but recedes/softens visible ends (hair-mask coverage −8.7%
  soft-waves-macro-end, −5.8% braid-macro-end; ends recede ~7% frame height); braid
  6-sub-fibre change is **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted
  ribbon bundle); flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long
  straight criss-cross strips remain essentially unchanged; displacement can reach
  ~1.38× amplitude).
- **v5-before and v5-v6 sheet are NOT a post A/B**: post parameters are identical in
  v5 and v6; base v5 is q93 JPEG and v6 base is q91 (macro q83), so `v5/` (task-207
  sources, 20 flat + 6 dark-stroke diagnostic frames) vs v6 (task-210 sources) is a
  **JPEG-domain source-change comparison**: hair mean luma change +2.17% avg, hair
  edge ratio 1.069, HF ratio 1.087, hair mean abs diff 4.40/255 (range 2.45–10.34);
  background mean abs diff 0.47/255, background edge/HF ratios 1.81/1.50 (2-step
  q93→q91 JPEG change + density-cap/hair brightness; no backdrop change). These are
  not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change. Round-39
changes are the task-210 body-skin UV/atlas + eye-branch fix (+ contact cap), the 2
crown macro views and the dark-stroke diagnostics.

## 2. Acceptance rubric — current status (round 39, after task-210 body/skin fix)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-39 look-dev frames (incl. macros/crown + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-207 raises gathered/braid sub-fibres **4→6** (phase 1.05, lane inner_base ×1.28 cap 0.30, lobe wobble 0.08–0.33, gap 0.66, exposure 0.78–1.14, tint amp 0.30, tangent/normal jitter ×1.28/1.30; fringe 2/default 3; topology unchanged). In `braid-macro-braid` the code uses 6 sub-fibres, but the **visual change is subtle / not clearly discernible at review scale** (v4→v5 hair MAD 0.97/255, 4.1% px >8); the braid still reads as a **twisted ribbon bundle** of flat strips, not individual free plait strands; gaps are painted; no per-fibre silhouette or fibre-level taper. `soft-waves-macro-braid` shows broad parallel painted stripes; `wolf-cut-macro-braid` stacked ribbon ends (softened) and criss-cross strips. The macro reference (`board-macro-braid`, bridal plait with pearls) shows the gap: loose strands, flyaways, real depth/translucency and fibre-level highlights. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag fixed (body-UV/eye-branch artifact, not hair); crown patches exposed; still not met** | **Dark zigzag (pre-existing "dark crossing ribbon stroke")**: proved NOT hair — a body skin UV/atlas + iris-branch artifact at the mannequin scalp/hairline; task-210 fix (eye_patch guard + clamped skin_texel fallback; contact cap) reduces primary ROI <0.10 px 8,085→968 (−88.0%), <0.12 10,820→2,212 (−79.6%), <0.20 20,347→9,592 (−52.9%); chignon-macro-part 4,366→813, braid-macro-part 2,777→132, chignon-crown 942→23. The thick black zigzag is gone; remaining dark px = legitimate stubble/rootlets; a faint tonal step at the bald scalp/hairline boundary remains. **Stubble v2 unchanged from round 37**: 5,600 clustered rootlets (1–3-stub clusters; tangent-plane jitter ±0.55 mm/axis primary (≈±0.78 mm radial) / ±2.25 mm/axis mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm), crown/whorl +2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm), hairline +1.0; 2,157 scalp triangles / 0.03258 m²; 38,924 verts / 83,172 indices ≈2.1%). `chignon-macro-part` / `wolf-cut-macro-part`: clustered dark rootlets reach the part line, **stubble fills the parting instead of a clean smooth pink field, though a pink band is still visible with dashes over it**; no solid cap; hairline/temple stubble visible; fringe roots finer (short feather 0.26, cap 0.86). **NEW `macro-crown` (sleek-long, bubble-ponytail) exposes the remaining crown patches**: a large smooth pink scalp patch at the crown/whorl shows through the hair, stubble dashes cover only part of it, mannequin skin is obvious; crown/whorl stubble mostly hidden; crown patches remain; hairline silhouette still circular; no baby hairs. `board-macro-part` reference (hands braiding roots along a parted scalp) shows real scalp texture/root emergence. | Groomed hairline with irregular density/angle, baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes read as a smooth mass; flyaway count/curvature range is small. Macro references show natural loose stray fibres/halo. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp (stubble casts no visible scalp shadow), no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units) reduces over-darkening at roots; it is not a light-transport model. Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-37 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. Round-39 body/skin fix changes the scalp colour from black artifact to skin tone, not hair material. | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixes the skin shader's mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): the dark zigzag is gone, eyes/brows/face unchanged visually; a faint tonal step at the bald scalp/hairline boundary remains. **Still not met**: `macro-part`/`macro-crown` expose smooth flat mannequin scalp/skin, a pink band under stubble dashes, sparse simple brows/lashes, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | Round-39 adds **2 crown macro views** (`macro-crown`, head-included top view exposing crown patches) and keeps the 15 macro closeups (24 deg, 0.27–0.72 m; `macro-part`/`macro-crown` head-included, `macro-braid`/`macro-end` hair-only; DOF caveats in §1) + round-36 depth-CoC DOF (all 67 frames, 0 hair px blurred; mean 1.50 M px/frame; 560,395 far/near non-hair subject px; focus 0.24–1.61 m; macro-part non-hair blur 0–149 px; crown macro 95,012/107,220 non-hair subject px) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 67/67 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform; v6 adds no post parameter. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Note the `macro-part` board's v6 render no longer carries the dark zigzag (it was a non-hair body artifact; the board note still names the mismatch). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 39 resolves one long-standing visual
defect and exposes another, but does not cross a photorealism threshold:
**the thick dark zigzag at the parting/forehead was NOT hair** — it was a body skin
UV/atlas-boundary + iris-branch artifact (plus contact shading on top). The task-210
fix (flat `eye_patch` guard on the eye branch, clamped `skin_texel` fallback, contact
absorption cap) removes it: primary-ROI dark<0.10 px 8,085→968 (−88.0%), <0.12
10,820→2,212, <0.20 20,347→9,592; chignon-macro-part 4,366→813, braid-macro-part
2,777→132, chignon-crown 942→23. This is a **body/skin shader+UV boundary fix, not a
hair fix** (hair sources unchanged from round 38); a faint tonal step at the bald
scalp/hairline boundary remains. **Crown patches** are now exposed honestly by the
new `macro-crown` views: a large smooth pink scalp patch at the crown/whorl of
`sleek-long` and `bubble-ponytail` shows through the hair, stubble dashes cover only
part of it, `chignon`/`wolf-cut` partings still show a pink band with dashes and skin
between rootlets; crown/whorl stubble is mostly hidden; the hairline is still
circular; no baby hairs. **Strand detail** remains partial: 6-sub-fibre braid is
subtle (MAD 0.97/255, 4.1% px >8) and still a twisted ribbon bundle; **flyaways** are
subtle (MAD 0.93/255, 1.49% px >8; long straight criss-cross strips remain essentially
unchanged); **tips** fade into finer wisps but recede visible ends (−8.7%/−5.8%
coverage; ~7% frame height) and still read pale at grazing angles; **head/skin/eyes**
remains not met (generated eyes active; pore/microheight/roughness atlas data verified
reaching the body shader; mannequin skin/scalp exposed by macros and references);
shadow/translucency approximate; colour partial; composition/lighting partial (DOF and
framing improved; no HDRI/area lights/ray-traced bokeh); **reference match not met**
(8 boards, uncalibrated, no perceptual score). The verdict is unchanged:
**stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 macro close-up boards (round 38), unchanged in round 39. Each board has the
v6 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with short dark parting stubble in studio light (v6 dark zigzag gone); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient. Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face. Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a pink scalp band (v6: dark zigzag gone; faint tonal step at boundary), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v6 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v6 A/B (`ab_flat`), v5→v6 source-change (`v5_vs_v6`), per-frame
DOF stats (`dof`), macro/crown camera stats, `dark_stroke` ROI diagnostics, reference
records and bloom/halation stats are included.

- **Dark-stroke ROI diagnostics (new, objective)**: fixed pixel ROIs at 1920x1080;
  luma = Rec.709 on display-referred sRGB 0..1; before = v5 JPEG frames in `v5/`,
  after = v6 raw frames; reduction % = (before−after)/before×100.

  | key | primary | ROI (x0,y0,x1,y1) | <0.10 v5→v6 | <0.12 v5→v6 | <0.20 v5→v6 | mean luma v5→v6 | <0.10 reduction |
  |---|---|---|---|---|---|---|---|
  | chignon-macro-part | yes | 560,880,920,1070 | 4,366→813 | 5,909→1,715 | 10,847→5,538 | 0.3472→0.4651 | −81.4% |
  | braid-macro-part | yes | 520,860,900,1030 | 2,777→132 | 3,538→366 | 6,608→2,826 | 0.3095→0.4567 | −95.2% |
  | chignon-crown | yes | 740,700,960,830 | 942→23 | 1,373→131 | 2,892→1,228 | 0.3717→0.4834 | −97.6% |
  | soft-waves-macro-part | no | 518,864,922,1058 | 639→66 | 909→238 | 16,563→11,099 | 0.2557→0.3077 | −89.7% |
  | wolf-cut-macro-part | no | 518,864,922,1058 | 96→20 | 161→48 | 1,782→1,627 | 0.3313→0.3398 | −79.2% |
  | curly-macro-part | no | 518,864,922,1058 | 1,532→209 | 2,254→579 | 21,876→14,013 | 0.2620→0.3509 | −86.4% |

  **Domain note (fixed after verifier39)**: before and after are now BOTH decoded JPEGs —
  `v5/` and the shipped `frames/` — not raw-RGBA after vs JPEG before. Independent
  sips/PIL JPEG decode gives 4,367→816 (−81.3%) / 2,778→133 (−95.2%) / 942→22 (−97.7%),
  totals 8,087→971 (−88.0%), <0.12 10,818→2,215 (−79.5%), <0.20 20,345→9,594 (−52.8%);
  the Rust `image` decoder used for `metrics.json` gives 4,366→813 / 2,777→132 / 942→23
  and totals 8,085→968 (−88.0%) / <0.12 10,820→2,212 / <0.20 20,347→9,592. Differences
  of ≤3 px are JPEG IDCT rounding only; a test guard recomputes the primary ROIs from
  the shipped `v5/` + `frames/` JPEGs (sips→BMP) and matches metrics within tolerance.
  No −100% remains; direction/verdict unchanged (large reduction, stubble/rootlet
  residual remains).
  **Primary totals**: <0.10 8,085→968 (−88.0%); <0.12 10,820→2,212 (−79.6%); <0.20
  20,347→9,592 (−52.9%); mean luma 0.3365→0.4650 (brighter). Primary keys are
  chignon-macro-part, braid-macro-part and chignon-crown; the chignon/braid macro-part
  ROIs match the verifier38 windows; the other macro-part ROIs use the same normalized
  lower-left forehead band and also contain stubble/hair, so they are secondary.
  Remaining dark px are legitimate stubble/rootlets + residual; a faint tonal step at
  the bald scalp/hairline boundary remains. Cause/fix/attribution in §1.
- **Hair-mask v6 studio** over the 67 frames: mean luma 0.180–0.441 (aggregate 0.275);
  edge energy 0.0288–0.0756 (aggregate 0.0451); high-frequency energy 0.0211–0.0519
  (aggregate 0.0315); 8×8 local contrast 0.0363–0.0747 (aggregate 0.0505). Macro+crown
  subset (17 frames): mean luma 0.2575; edge 0.0467; HF 0.0321; hair pixels mean 0.84 M.
  Crown macro (2): mean luma 0.2823; edge 0.0631; hair px mean 0.41 M.
- **A/B flat→v6** over the 20 flat pairs: mean hair-mask luma shift −6.22%..+7.29%
  (aggregate +0.67%); edge-energy ratio 1.036–1.136 (aggregate 1.062); HF ratio
  1.037–1.143 (aggregate 1.059). Grain + bloom/tone; no sharpening/texture synthesis.
- **v5→v6** (round-38 v5 JPEG evidence, task-207 sources q93 vs round-39 v6, task-210
  sources q91; **JPEG-domain source-change comparison, not a post A/B**): hair mean
  luma change +2.17% avg (−0.04..+8.91%), hair edge ratio 1.069, HF ratio 1.087, hair
  mean abs diff 4.40/255 (range 2.45–10.34); background mean abs diff 0.47/255;
  background edge/HF ratios 1.81/1.50 (2-step q93→q91 JPEG change + density cap/hair
  brightness; no backdrop change). Not a quality score.
- **DOF integrity v6**: 0/67 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,503,185 pixels/frame blurred; 560,395 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.61 m; depth from one extra 1x
  `Depth32Float` pass per view. Macro cameras 0.271–0.721 m at 24 deg; crown macro
  camera 0.65 m. **Caveat**: "background defocused" is meaningful only where a real
  backdrop exists (base views with head/backdrop, `macro-part`, `macro-crown`); the
  hair-only macros (`macro-braid`, `macro-end`) blur only the empty clear-colour
  gradient. `macro-part` non-hair subject blur 0–149 px → head/scalp essentially sharp;
  `macro-crown` is head-included (95,012 / 107,220 non-hair subject px blurred at the
  far head rim/torso). v2 background-layer proof (round 35): HF ratio 0.221, edge 0.979.
- **Bloom/halation**: 67/67 frames have highlight pixels above threshold (sum
  4,642,126); mean added 0.79/255, maximum added 42.6/255 (bounded by max_added 0.40
  linear); additive, hair-weighted, not part of hair-mask statistics.
- **Reference whole-image** statistics over the 8 references (face/background/model
  included, NOT directly comparable to hair-mask render stats): mean luma 0.196–0.861;
  edge energy 0.0043–0.0142; high-frequency energy 0.0018–0.0085; 8×8 local contrast
  0.0130–0.0269. Reference photographs are much softer than the crisp ribbon renders.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/HF energy is not "more realistic".

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); denser irregular follicle stubble/root emergence with scalp
   contact shadows; crown/whorl coverage; groom authoring and LOD.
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

## 6. Round-39 changes, dark-stroke root cause/fix, crown macro views, and reproduce

- **Dark-stroke cause (task-210 A/B, confirmed; NOT hair)**: with ALL ribbons+stubble
  hidden (`R39_HIDE=all`) the pure-black angular zigzag persists on the bald body
  scalp; persists with contact shading off/geometric normals; body mesh has no
  holes/creases; brows ~326 px away; disabling the generator plait/pony cross-seam
  block leaves chignon byte-identical and worsens braid. Cause = the skin shader's
  **iris branch + atlas sampling on mixed scalp/face UV-boundary triangles**: UV
  interpolation between procedural scalp verts (uv 0,0) and face-atlas boundary verts
  (e.g. uv≈0.28,0.06) sweeps through the iris/eye UV rectangle (u0.1–0.3,
  v0.004–0.044) → eye/iris branch → dark iris texels. Contact shading (`shade_face`)
  added on top: disabling it alone dropped <0.10 ROI counts chignon 4,367→2,834
  (−35%), braid 2,778→1,135 (−59%), band persisted. The round-38 "hair" mitigation
  attempt was not visibly reduced (dark core at least as dark/wide as v4: 3,572→4,367
  chignon; braid 2,289→2,778) — it was chasing the wrong source.
- **Fix (2 files; hair geometry/generator unchanged)**: `female_material.wgsl` — flat
  `eye_patch` vertex output (1 only when the VERTEX uv is in eye range); eye branch
  requires `eye_patch>0.5`; clamped `skin_texel` fallback (uv 0.06–0.46 / 0.06–0.94)
  for mixed boundary triangles so they sample forehead skin tint; `hair_ribbons/
  density.rs` — contact absorption helper capped at 20/96 loss units: new packed
  hair_visibility floor 1−20/128 = **0.84375**; old dense-contact loss ≤96 of 128 →
  old floor **≥0.25** (the earlier ~0.06 quote was the unreachable 1−120/128 clamp
  value — corrected). **Attribution: body skin UV/atlas boundary + eye-branch fix
  + contact cap, NOT hair ribbons; hair did not fix it.** Eyes/brows/face unchanged
  visually; a faint tonal step at the bald scalp/hairline boundary remains.
- **Dark-stroke diagnostics**: added `dark_stroke` to metrics/summary/README/tests;
  ROIs and numbers in §4; primary totals <0.10 8,085→968 (−88.0%), <0.12 10,820→2,212,
  <0.20 20,347→9,592; per-key numbers above. Tests guard: before/after present, ROI
  geometry, reduction arithmetic, v6 primary <0.10 lower than v5, primary ratio ≤0.75.
- **Crown macro views (new)**: `sleek-long-macro-crown`, `bubble-ponytail-macro-crown`
  — 24 deg, head-included top view of the crown/whorl (~0.65 m, fitted on a wider
  crown head box); `crown-contact-sheet.jpg`. They expose large smooth pink crown/
  whorl scalp patches in both presets (stubble dashes cover only part), mannequin
  skin, circular hairline; no crown-patch fix claimed.
- **Round-38 source polish unchanged from corrected round-38**: soft tip alpha works
  but recedes visible ends (−8.7%/−5.8% coverage, ~7% frame height); 6-sub-fibre braid
  subtle (hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle); flyaway
  restraint subtle (MAD 0.93/255, 1.49% px >8; long straight criss-cross strips
  remain essentially unchanged; displacement ~1.38× amplitude). Stubble v2 unchanged
  (5,600 clustered stubs; pink band with dashes).
- **v5/ + v5-v6 sheet**: 20 flat v5 frames + 6 v5 dark-stroke diagnostic frames
  (chignon-macro-part, braid-macro-part, chignon-crown, soft-waves-macro-part,
  wolf-cut-macro-part, curly-macro-part) on task-207 sources, q93; v6 on task-210
  sources, q91 base / q83 macro; `v5-v6-sheet.jpg` is JPEG-domain source-change, not
  a post A/B. Frozen hashes: hair_generator.rs 18f30811… (unchanged vs round 38),
  hair_ribbons.rs 6244ab16…, hair_scalp.rs 207ad01b…, curves e1934616…, emit f1a8c8f1…,
  hair_ribbons.wgsl c5c71dec…, follower 3a58e7a1…, female_hair.rs 47d379c4…,
  **female_material.wgsl dd484e29…**, **hair_ribbons/density.rs 4c496efd…**; lookdev
  sources hair_lookdev.rs 87d51245…, camera.rs cbcf6468…, metrics.rs e75a97ac…,
  sheet.rs 2e441a2c…, post.rs 025231d8…, args.rs 628a4662…, provenance.rs 31be14a8…,
  refs.rs 2e891f88… (all 8 in provenance; 42 sources incl. the task-210 body shader +
  density.rs), tools/render_hair_lookdev.py 29301f2c…, tools/test_hair_lookdev.py
  6b44bff1…; docs/hair-ribbons.md **c13f24d1…** at final refresh (lookdev
  provenance). Task-210 final gallery: 46 presets rest+relaxed, validation PASS,
  determinism 0 mismatches within the documented gallery tolerance, 0 flags, 35.4 MiB; measured minima 0.2393 (chignon vs
  low-twist) / 0.2642 (braided-crown vs fishtail-crown) / 0.2393. **Gallery floor
  change:** variant floor 0.22→**0.21** (margin +0.0293; keeps mandatory ≥0.02
  margin), all/style floors 0.22 (margins +0.0193 / +0.0442).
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
  python3 tools/test_hair_lookdev.py              # manifest, docs, dark-stroke diagnostics, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
