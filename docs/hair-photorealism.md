# Hair photorealism: honest acceptance rubric, current status and reference board

**Status (round 37, task-204/205; look-dev v4 with macro views): the current hair
result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic.**
It is not a photoreal human-hair render, no photograph-reference validation has been
performed, and all presentation work is **image-space post**: it does not change hair
geometry, BSDF, lighting, AO/self-shadow or physics and adds no hair detail. Round 37
(v4) keeps the round-36 v3 post chain **unchanged** (portrait post + real-depth-CoC
subject-aware DOF, hair pinned sharp), rebuilds on the frozen **task-204** sources
(stubble v2 clusters, tip/fringe polish) and adds **15 macro hair closeups** (5 presets
x 3 views at 24 deg) so the remaining gaps are easier to judge honestly. The plan
remains to stop calling this work "photoreal" — historical preset/section names are
kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(65 v4 frames = 10 presets x 5 base views + 5 macro presets x 3 macro views, 1920x1080
4x MSAA on Metal; 20 flat-grey A/B captures; 20 round-36 v3 before-frames in `v3/`;
flat-vs-v4 and v3-vs-v4 sheets; `macro-contact-sheet.jpg`; 12 depth/CoC maps; 4
reference boards; metrics/provenance/logs; **35.32 MiB**, 41 sources / 134 outputs;
raised budget 34–40 MiB for the 15 extra frames). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro views are not a fix: they
are closer, hair-focused evidence that makes the remaining defects (painted strand
stripes, sparse rootlet dashes, pale/grazing tips, ribbon-tab ends, mannequin scalp)
more visible.

Round-37 presentation layers, all image-space and all **not** evidence of realism:

- **v4 = round-36 v3 post chain unchanged** (no new post parameter): portrait chain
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
- **Macro views**: `macro-braid` = hair-only 24 deg plait/strand-body closeup;
  `macro-end` = hair-only lowest tip-cluster closeup (for chignon the ends are coiled
  in the bun, so it frames the bun); `macro-part` = **head-included** 24 deg top-front
  crown/parting/hairline closeup so the scalp skin under the stubble is visible.
  Macro cameras are refit from the actual framed **hair-subset bounds** (bbox centre,
  whole subset inside the frame with margin, like the base views; 0.27–0.72 m at
  24 deg) so the framed subset is not cropped; focus = camera target distance, hair
  pinned sharp. **DOF caveat**: the hair-only macros (`macro-braid`, `macro-end`) have
  no real backdrop — their "background" is only the empty clear-colour gradient (the
  blurred pixels are that clear field, so "background defocused" is vacuous there);
  only `macro-part` and base views that include the head/backdrop have a real backdrop.
  In `macro-part` only 0–80 non-hair subject pixels (far crown/scalp rim) get CoC → the
  head/scalp is **essentially sharp**, not defocused. Macro frames are JPEG q86 (base
  frames q93) to fit the raised budget. `macro-braid` is a close 24 deg lens, not a
  true 1:1 macro; `macro-end`/`macro-braid` do not include the head.
- **v3-before and v3-v4 sheet are NOT a post A/B**: post parameters are identical in
  v3 and v4, and the round-36 frames exist only as q94 JPEG evidence. `v3/` (20 flat
  views, task-201 sources) vs v4 (task-204 sources) is a **JPEG-domain source-change
  comparison** (task-204 geometry/pigment + JPEG q94→q93). Deltas: hair mean luma
  change +0.33% avg (−0.48..+1.54%), hair edge ratio 0.985, HF ratio 0.995, hair mean
  abs diff 1.98–7.52/255; background mean abs diff 0.50/255, background edge/HF ratios
  1.73/1.46 (mostly the one-step q94→q93 JPEG change, not a backdrop change). These
  are not quality scores.
- **Round-36 DOF proof history / JPEG caveat**: raw-RGBA v2→v3 hair mean abs diff 0.0
  and hair edge/HF ratio 1.000 in every pair; shipped q94 JPEGs then showed only
  block-edge bleed at hair edges (5.11% hair-mask px, max 11/255, 0 after eroding
  8 px; interior identical). No v2-before pair exists in v4; hair protection is
  structural (CoC pinned 0) and recorded per frame (`dof.hair_pixels_blurred = 0`).

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change. The
round-36 portrait chain and depth-CoC DOF cannot make the geometry, optics or head
photographic; the new macro views do not add hair detail.

## 2. Acceptance rubric — current status (round 37, after task-204 stubble v2/tip fringe)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-37 look-dev frames (incl. macros) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met; macros expose the gap** | Multi-filament ribbon shading (2–4 sub-filament lobes, painted gaps/edge breakup, per-filament tint/exposure) still makes braid/wave bodies read as bundles with striations. The new macros show the limit plainly: `soft-waves-macro-braid` resolves broad parallel painted stripes on ribbon sheets (no individual fibres), `braid-macro-braid` shows a rope-bundle plait made of flat overlapping strips, `wolf-cut-macro-braid` shows stacked ribbons with square/clipped ends, translucent overlaps and criss-cross flyaway strips. There is no per-fibre silhouette, no fibre-level taper/split ends; gaps are painted, not real separations. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, fibre-level anti-aliasing and LOD; order-of-magnitude more groom detail and budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — improved again (stubble v2), still not met** | Task-204 stubble v2: **5,600 stubs in 1–3-stub follicle clusters** (from 12,000 candidates; tangent-plane jitter ±0.55 mm/axis primary (≈±0.78 mm radial) and ±2.25 mm/axis mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments, bend/curl/sag variation; seam weight +3.4 (60 mm), crown/whorl +2.8 smooth falloff **20–75 mm** around (0, 0.815, 0.020) (≈0.84 at 55 mm), hairline +1.0; canonical 38,924 verts / 83,172 indices ≈2.1% of ribbon verts; chignon 2,556 seam / 2,654 crown stubs; closest stub 0.02–0.03 mm from part centre). In the new `macro-part` views (chignon, wolf-cut, braid, soft-waves, curly) the widest parting centres/crown are filled with **denser, clustered dark rootlets reaching the part line** — stubble fills the parting instead of a clean smooth pink field, though a **pink band is still visible with dashes over it**; no solid cap; hairline/temple stubble is visible; fringe roots are finer (short fringe feather 0.26, short-fringe root-width cap 0.86; `wolf-cut-macro-part` shows finer strands rather than chunky tabs). **Still not met**: the rootlet layer is sparse — skin is clearly visible between/around the short dark dashes; clusters still read as short rootlet dashes, not dense irregular follicular emergence with baby hairs; a **pre-existing dark crossing ribbon stroke** lies across the forehead/parting seam (`chignon-macro-part`, `braid-macro-part`, `chignon-crown`; also in the `chignon-crown` base view); crown/whorl stubble is mostly hidden under ribbons; crown patches remain (`sleek-long`, `bubble-ponytail`); some fringe ends remain flat ribbon tabs; the hairline silhouette is still too circular; no baby-hair cards/strands. | Groomed hairline with irregular density/angle, dedicated baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak (macros show many thin strips but still ribbon-like)** | Task-196 flyaway wisps remain 1–3 thin low-opacity ribbons per guide. In the macros, `wolf-cut-macro-part`/`wolf-cut-macro-braid` show many crossing/pale wisp strips and loops, `soft-waves-macro-end` shows staggered fine wisps; they add broken silhouette interest. But they are ribbon strips (flat, translucent, sometimes pale/grey at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; flyaway count/curvature range is small. Bloom/halation is image-space glow and does not create wisps. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp (stubble casts no visible scalp shadow), no translucency through wisp tips. Bloom/halation is additive glow, not transported light; depth-CoC is focus, not light transport. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips/fringe improved, still not met** | Task-204 tip polish: trim short 1.0–8.0% / long 1.2–11.7% (was 9.7/17.5), flyaway ×1.55 max 18.1% (was 33.25), tip width ±19% (was ±31%); emit blends tip rgb 55% toward 0.70·rgb+floor and exposure −20% over the last 28%; shader `tip_dim = 1−0.35·smoothstep(0.76,1,arc)` on fill/front-fill. In `soft-waves-macro-end` the ends read **darker and less frosted/forked** than round 36, with staggered wisps retained; `braid-macro-end` is less pale. **Still not met**: the very ends still catch light at grazing angles and read pale/grey against the dark backdrop; `soft-waves-macro-end` remains lighter at the tips than mid-strand; highlights are still broad smooth bands, `salt-and-pepper` reads as speckled noise, dark hair loses internal detail and several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble is uniformly dark across presets; bloom is image-space glow. | Per-fibre pigment and highlight variation, more accurate cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + generated sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers, defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. **Round-37 verification**: the pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` (via `female_eyes::MATERIAL_SHADER`) samples the atlas parameter half at `material_uv = uv + (0.5,0)`: `parameters.r` = roughness (clamp 0.15–0.9 → `skin_area_highlight` GGX), `parameters.g` = oil/sebum coat, `parameters.b` = microheight (`0.5 + height/0.002`) sampled by `filtered_microheight(±x/±y)` → normal gradient. So the data already reaches the body shader; no new wiring/material edits and no fake post pores were added. **Still not met**: the head is a synthetic mannequin — `macro-part` exposes the flat smooth scalp/skin with mottled patches, sparse simple brows/lashes, simple mouth/expression, uncanny proportions; `macro-end`/`braid` show flat painted strips where real ends would have cuticles. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | Round-37 adds **15 macro closeups** (24 deg, 0.27–0.72 m after bbox refit; focus on hair; hair sharp; `macro-part` includes the scalp; only `macro-part`/base head views have a real backdrop to defocus — hair-only macros blur just the clear-colour gradient) that make hair-focused presentation much stronger for judging detail, plus the round-36 depth-CoC subject-aware DOF (all 65 frames: 0 hair pixels blurred; mean 1.50 M px/frame blurred; 338,738 far/near non-hair subject pixels; focus 0.24–1.61 m) and the round-35 portrait chain (floor/pool/bokeh backdrop, hair-weighted bloom/halation — 64/65 frames have highlights, bounded; tone/vignette/grain). **Still missing**: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows cast on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render (explicit 1x pass because the renderer does not retain MSAA depth); backdrop is procedural; grain is uniform; macro framing is 24 deg, not a true 1:1 macro; v4 adds no new post parameter. | Real studio HDRI/area-light rig with soft shadows and bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping; keep post clearly separated from render evidence. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a match)** | The four reference boards (unchanged) pair a v4 base-view render with a Pexels photo of a *different* person, hair type, length, colour, pose, lighting, lens and background (see §3 and `references/CREDITS.md`); no macro-reference pairs exist (no matching macro photos were sourced). They are qualitative prompts, explicitly **not a calibrated match**, with no perceptual/similarity score. Nobody has rated these images as photorealistic; this document asserts the opposite. | Matched-capability captures (same style/pose/colour/lighting/lens), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render); iteration against measured gaps. |

**Bottom line: 0 of 8 criteria are met.** Round 37 improves two criteria within their
"partial" band without crossing a threshold: **hairline/parting/scalp** is improved
again by stubble v2 (5,600 clustered rootlets; widest parting centres now carry
denser clustered dark rootlets reaching the part line — stubble fills the parting
instead of a clean smooth pink field, though a pink band is still visible with dashes
over it, and a pre-existing dark crossing ribbon stroke remains across the
forehead/parting seam; no solid cap; fringe roots finer) but the rootlet layer is
still sparse with skin visible between dashes, crown/whorl stubble is mostly hidden,
crown patches remain, and the hairline is still circular; **colour/tips** improves (darker, less
frosted/forked ends, staggered wisps retained) though ends still catch light pale at
grazing angles. **Composition/lighting/DOF** is improved by the 15 macro closeups and
the depth-CoC focus, still an image-space approximation without ray-traced lens bokeh
or HDRI/area lights. **Strand detail** remains partial and the macros make the
ribbon/painted-stripe limitation plainer. **Head/skin/eyes** remains not met —
generated eyes are active and the pore/microheight/roughness atlas data is verified
to reach the body shader, but the head still reads as a synthetic mannequin.
Shadow/translucency remains approximate; flyaways weak; reference match not
attempted. The verdict is unchanged: **stylised look-dev on a synthetic mannequin,
not photorealism.**

## 3. Reference board — licensed photographs, qualitative only

The four boards are in `.../lookdev/reference-boards/` (built from v4 base frames;
unchanged pairing). Each board has the studio render on the left, the licensed
photograph on the right, captions naming both, and a printed mismatch note. Originals,
license and per-board notes: `.../lookdev/references/CREDITS.md`.

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with short dark parting stubble in studio light; different texture/pose/colour. |

All four are covered by the [Pexels License](https://www.pexels.com/license/) (free to
use; attribution not required, credited here). One file carries an inherited EXIF
`artist` tag (`www.renatocardosofotografo.com.br` on the waves photo); the Pexels-listed
author is Alexander Mass and that is the credit used — see `references/CREDITS.md`.
They are **not** Voxy output and must not be presented as such. **These are not
calibrated matches:** pose, lighting, lens, depth of field, hair type, colour, styling
and post differ in every pair. The boards are qualitative prompts for the rubric and
guard against overclaim; they are not a similarity score, perceptual validation or
evidence of photorealism. The new macro views have no reference pairs.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per v4 frame, display-referred statistics over the
hair mask (from a hair-only render vs the flat clear colour): mean/percentile Rec.709
luma, mean RGB, saturation, edge energy (mean absolute luminance gradient),
high-frequency energy (mean |luma − 3×3 mean|), 8×8 local contrast, edge pixels,
clipped fraction. Flat→v4 (`ab_flat`), v3→v4 source-change (`v4_vs_v3`), per-frame
DOF stats (`dof`), macro camera stats, and bloom/halation stats are included.

- **Hair-mask v4 studio** over the 65 frames: mean luma 0.179–0.405 (aggregate 0.263);
  edge energy 0.0241–0.0604 (aggregate 0.0394); high-frequency energy 0.0172–0.0411
  (aggregate 0.0276); 8×8 local contrast 0.0303–0.0655 (aggregate 0.0450).
  Macro subset (15 frames, after the bbox refit): mean luma 0.2447; edge 0.0397;
  HF 0.0272; hair pixels mean 0.91 M.
- **A/B flat→v4** over the 20 flat pairs: mean hair-mask luma shift −7.17%..+6.28%
  (aggregate +0.12%); edge-energy ratio 1.041–1.153 (aggregate 1.075); HF ratio
  1.041–1.161 (aggregate 1.072). This is the uniform 2/255 grain plus subtle bloom/tone;
  no sharpening or texture synthesis.
- **v3→v4** (round-36 v3 JPEG evidence, task-201 sources vs round-37 v4, task-204
  sources; **JPEG-domain source-change comparison, not a post A/B**): hair mean luma
  change −0.48%..+1.54% (aggregate +0.33%); hair edge ratio 0.985, HF ratio 0.995;
  hair mean abs diff 1.98–7.52/255; background mean abs diff 0.50/255; background
  edge/HF ratios 1.73/1.46 (dominated by the one-step q94→q93 JPEG change, not a
  backdrop change). No perceptual verdict may be drawn from these deltas.
- **DOF integrity v4**: 0/65 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,497,932 pixels/frame blurred; 338,738 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.61 m; depth from one extra
  1x `Depth32Float` pass per view (near 0.01 m, far 10 m; deadzone 0.22; max CoC 9 px;
  falloff 1.3; sigma 4.05 px). Macro cameras 0.27–0.72 m at 24 deg after the bbox
  refit. **Caveat**: "background defocused" is meaningful only where a real backdrop
  exists (base views with head/backdrop and `macro-part`); the hair-only macros
  (`macro-braid`, `macro-end`) blur only the empty clear-colour gradient (their
  `background_pixels_blurred` is just that clear field). In `macro-part` only 0–80
  non-hair subject pixels (far crown/scalp rim) are blurred → the head/scalp is
  essentially sharp. v2 background-layer proof (round 35): HF ratio 0.221, edge 0.979.
- **Bloom/halation**: 64/65 frames have highlight pixels above threshold (sum
  3,230,542); mean added 0.64/255, maximum added 42.6/255 (bounded by max_added 0.40
  linear); additive, hair-weighted, not part of the hair-mask statistics.
- **Reference whole-image** statistics (face/background/lens included, so NOT directly
  comparable to hair-mask render stats): mean luma 0.196–0.587; edge energy
  0.0043–0.0084; high-frequency energy 0.0018–0.0046; 8×8 local contrast
  0.0130–0.0184. Reference photographs are much softer than the crisp ribbon renders;
  qualitative signal only, not a perceptual score.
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
   camera (incl. macro references); pre-registered perceptual study with explicit
   thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-37 changes, macro views, skin check, and reproduce

- **15 macro views (v4)**: `macro-braid` (hair-only 24 deg plait/strand body),
  `macro-end` (hair-only lowest tip cluster; chignon = tucked bun), `macro-part`
  (head-included 24 deg crown/parting/hairline stubble + scalp) for braid, soft-waves,
  curly, chignon, wolf-cut. Cameras fitted from arc-aware strand samples
  (`camera::macro_camera`), now **refit from the actual framed hair-subset bounds**
  (bbox centre, full subset inside frame with margin; 0.27–0.72 m, fov 24 deg) so the
  framed subset is not cropped; same depth-CoC (focus = camera target distance; hair
  pinned sharp). **DOF caveat**: hair-only macros have only the clear-colour gradient
  as "background" (no real backdrop); `macro-part` and base head/backdrop views have a
  real backdrop; `macro-part` non-hair subject blur is only 0–80 px (head/scalp
  essentially sharp). Per-preset views: 5 base views for all 10 presets + 3 macro
  views for 5 presets → 65 frames.
  `macro-contact-sheet.jpg` (5 x 3); `DOF_KEYS` = 6 keys (12 depth/CoC maps).
- **Task-204 frozen sources**: stubble v2 = 5,600 stubs in 1–3-stub follicle clusters
  (from 12,000 candidates; tangent-plane jitter ±0.55 mm/axis primary (≈±0.78 mm
  radial) / ±2.25 mm/axis mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments, bend 0.16–0.56 /
  curl ±0.7 / sag 0.08–0.24; seam +3.4 (60 mm), crown/whorl +2.8 smooth falloff
  20–75 mm (≈0.84 at 55 mm), hairline +1.0;
  38,924 verts / 83,172 indices ≈2.1% of ribbon verts; chignon 2,556 seam / 2,654
  crown stubs); tip polish (trim 1.0–8.0%/1.2–11.7%, flyaway ×1.55 max 18.1%, cap
  0.22; tip width ±19%; last-28% rgb blend toward 0.70·rgb+floor, exposure −20%;
  shader `tip_dim` 1−0.35·smoothstep(0.76,1,arc)); fringe (short feather 0.26, short
  root-width cap 0.86). Hashes: hair_ribbons.rs 4bc5cc64…, hair_scalp.rs 207ad01b…,
  curves ab3856f4…, emit d0ef85d8…, hair_ribbons.wgsl 988d4ae8…, follower 3a58e7a1…,
  female_hair.rs 47d379c4…; docs/hair-ribbons.md **3b2c6a1b…** at final refresh (lookdev
  provenance). Task-204's final frozen-tree gallery validated 46 presets rest+relaxed
  (validation PASS, determinism 0 mismatches, 0 flags, 35.4 MiB): measured minima
  0.2471 (chignon vs low-twist, all/variant) and 0.2665 (braided-crown vs
  fishtail-crown, style) against floors 0.22/0.22/0.22 (margins
  +0.0271/+0.0465/+0.0271).
- **Post unchanged**: v4 reuses the round-36 v3 post chain exactly (no new parameter).
  `v3/` = round-36 v3 frames on task-201 sources; `v3-v4-sheet.jpg` = JPEG-domain
  source-change before/after, not a post A/B. Round-36 raw-RGBA v2→v3 proof and JPEG
  block-edge caveat remain history (§1).
- **Skin microdetail verification (round 37)**: verified ACTIVE — `female_material.wgsl`
  samples the atlas parameter half (`material_uv = uv + (0.5,0)`): `parameters.r`
  roughness → `skin_area_highlight` GGX (0.15–0.9), `parameters.g` oil/sebum,
  `parameters.b` microheight → `filtered_microheight(±x/±y)` normal gradient;
  `atlas_for_parameters` packs them from FaceParameters (`skin_pores=1.0`,
  `skin_makeup=1.0` defaults). Not tint-only; no new wiring/material edits or
  post-space pores added. Generated eyes/brows/lashes untouched.
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  python3 tools/render_hair_lookdev.py            # render + reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, determinism rerun (incl. macros), DOF proof
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
